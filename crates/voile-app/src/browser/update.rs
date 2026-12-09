use std::path::PathBuf;

use iced::Task;
use iced::widget::operation;
use voile_core::link::{HistoryEntry, LinkTarget, MARKDOWN_EXTENSIONS, ScrollPosition, normalize};

use super::tab::{Restore, Tab, TabId};
use super::{Browser, Go, Message};
use crate::editor;
use crate::render::{self, PageLayout};

impl Browser {
    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Page(render::Message::LinkClicked(raw)) => self.follow_link(&raw),
            Message::Editor(message) => self.edit(message),
            Message::UndoKey { redo } => {
                let message = if redo {
                    editor::Message::Redo
                } else {
                    editor::Message::Undo
                };
                operation::is_focused(Self::address_id()).then(move |address| {
                    if address {
                        Task::none()
                    } else {
                        Task::done(Message::Editor(message.clone()))
                    }
                })
            }
            Message::MiddleClick(pressed) => {
                self.middle_click = pressed;
                Task::none()
            }
            Message::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers;
                Task::none()
            }
            Message::Back => self.step(Go::Back),
            Message::Forward => self.step(Go::Forward),
            Message::Reload => self.step(Go::Reload),
            Message::AddressChanged(text) => {
                self.address = text;
                Task::none()
            }
            Message::AddressSubmitted => self.submit_address(),
            Message::FocusAddress => operation::focus(Self::address_id())
                .chain(operation::select_all(Self::address_id())),
            Message::OpenDialog => self.open_dialog(),
            Message::FilesChosen(paths) => self.open_paths(&paths),
            Message::FileDropped(path) => self.open_paths(&[path]),
            Message::TabPressed(id) => {
                self.dragging = Some(id);
                self.activate(id)
            }
            Message::TabHovered(id) => {
                self.drag_over(id);
                Task::none()
            }
            Message::DragEnded => {
                self.dragging = None;
                Task::none()
            }
            Message::CloseTab(id) => self.request_close(id),
            Message::CloseActiveTab => self
                .active
                .map_or_else(Task::none, |id| self.request_close(id)),
            Message::CycleTab { forward } => self.cycle(forward),
            Message::ToggleTheme => {
                self.toggle_theme();
                Task::none()
            }
            Message::Remember(id, layout) => {
                self.remember(id, layout.as_ref());
                Task::none()
            }
            Message::Go(go) => self.go(go),
            Message::ExternalOpened(url, result) => {
                if let Err(error) = result {
                    self.status = Some(format!("無法開啟外部連結 {url}：{error}"));
                }
                Task::none()
            }
            message @ (Message::Save
            | Message::Prompt(..)
            | Message::Escape
            | Message::DraftDue
            | Message::CloseRequested) => self.saving(&message),
            Message::Watch(event) => self.watching(event),
        }
    }

    fn edit(&mut self, message: editor::Message) -> Task<Message> {
        let Some(loaded) = self
            .active_tab_mut()
            .and_then(|tab| tab.content.loaded_mut())
            .filter(|loaded| loaded.prompt.is_none())
        else {
            return Task::none();
        };
        let (task, changed) = loaded
            .editor
            .update(&mut loaded.document, &mut loaded.page, message);
        loaded.draft_dirty |= changed;
        let task = task.map(Message::Editor);
        if changed {
            Task::batch([task, self.schedule_draft()])
        } else {
            task
        }
    }

    fn follow_link(&mut self, raw: &str) -> Task<Message> {
        let new_tab = self.middle_click || self.modifiers.command();
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let target = LinkTarget::resolve(raw, &tab.base_dir());
        self.go_to(target, new_tab)
    }

    fn submit_address(&mut self) -> Task<Message> {
        let input = self.address.trim().trim_matches('"').trim().to_owned();
        if input.is_empty() {
            return Task::none();
        }
        let base = match self.active_tab() {
            Some(tab) => tab.base_dir(),
            None => std::env::current_dir().unwrap_or_default(),
        };
        let target = LinkTarget::resolve(&input, &base);
        let new_tab = self.active.is_none();
        self.go_to(target, new_tab)
    }

    fn go_to(&mut self, target: LinkTarget, new_tab: bool) -> Task<Message> {
        let entry = match target {
            LinkTarget::External(url) => return self.open_external(url),
            LinkTarget::Unsupported(url) => {
                self.status = Some(format!("不支援這種連結，未開啟：{url}"));
                return Task::none();
            }
            LinkTarget::SameDocument { anchor } => match self.active_tab() {
                Some(tab) => HistoryEntry::new(tab.path().to_path_buf(), anchor),
                None => return Task::none(),
            },
            LinkTarget::File { path, anchor } => HistoryEntry::new(path, anchor),
        };
        if !new_tab {
            return self.leave_then(Go::Push(entry));
        }
        if self.active.is_none() {
            return self.open_tab(entry, true);
        }
        self.status = Some(format!("已在新分頁開啟：{}", entry.path.display()));
        self.open_tab(entry, false)
    }

    fn step(&mut self, go: Go) -> Task<Message> {
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let possible = match go {
            Go::Back => tab.history.can_go_back(),
            Go::Forward => tab.history.can_go_forward(),
            Go::Reload | Go::Push(_) | Go::Activate(_) => true,
        };
        if possible {
            self.leave_then(go)
        } else {
            Task::none()
        }
    }

    fn leave_then(&self, go: Go) -> Task<Message> {
        let next = Task::done(Message::Go(go));
        if let Some(tab) = self.active_tab()
            && let Some(loaded) = tab.content.loaded()
        {
            let id = tab.id;
            return loaded
                .page
                .measure()
                .collect()
                .map(move |layouts| Message::Remember(id, layouts.into_iter().next()))
                .chain(next);
        }
        next
    }

    fn remember(&mut self, id: TabId, layout: Option<&PageLayout>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if let Some((block, within)) = layout.and_then(PageLayout::top_block) {
            tab.history.current_mut().position = Some(ScrollPosition { block, within });
        }
    }

    fn go(&mut self, go: Go) -> Task<Message> {
        self.status = None;
        if let Go::Activate(id) = go {
            if self.tab_index(id).is_some() {
                self.active = Some(id);
                return self.show_active(true);
            }
            return Task::none();
        }
        let theme = self.theme();
        let serial = self.new_serial();
        let Some(id) = self.active else {
            return Task::none();
        };
        if let Err(error) = self.persist(id) {
            self.status = Some(format!("無法寫入草稿，未離開這一頁：{error}"));
            return Task::none();
        }
        let Some(tab) = self.active_tab_mut() else {
            return Task::none();
        };
        let before = tab.path().to_path_buf();
        let moved = match go {
            Go::Push(entry) => {
                tab.history.push(entry);
                true
            }
            Go::Back => tab.history.back().is_some(),
            Go::Forward => tab.history.forward().is_some(),
            Go::Reload | Go::Activate(_) => false,
        };
        let same_page = moved && tab.path() == before && tab.content.loaded().is_some();
        if !same_page {
            tab.reload(&theme, serial);
            self.recover(id);
        }
        self.show_active(false)
    }

    pub(super) fn show_active(&mut self, fresh_view: bool) -> Task<Message> {
        let serial = self.new_serial();
        let Some(tab) = self.active_tab_mut() else {
            self.address.clear();
            return Task::none();
        };
        if fresh_view {
            tab.serial = serial;
        }
        let address = tab.path().display().to_string();
        let restore = tab.restore();
        self.address = address;
        match restore {
            Restore::Nothing => Task::none(),
            Restore::Scrolled(task) => task,
            Restore::MissingAnchor(anchor) => {
                self.status = Some(format!("這份文件裡找不到標題「#{anchor}」"));
                Task::none()
            }
        }
    }

    fn open_tab(&mut self, entry: HistoryEntry, activate: bool) -> Task<Message> {
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let tab = Tab::open(id, entry, &self.theme(), serial);
        let at = self
            .active
            .and_then(|active| self.tab_index(active))
            .map_or(self.tabs.len(), |index| index + 1);
        self.tabs.insert(at, tab);
        self.recover(id);
        match (activate, self.active) {
            (false, Some(_)) => Task::none(),
            (true, Some(_)) => self.leave_then(Go::Activate(id)),
            (_, None) => {
                self.active = Some(id);
                self.show_active(true)
            }
        }
    }

    pub(crate) fn open_paths(&mut self, paths: &[PathBuf]) -> Task<Message> {
        let mut first = None;
        for path in paths {
            let path = normalize(&std::path::absolute(path).unwrap_or_else(|_| path.clone()));
            let id = self.new_tab_id();
            let serial = self.new_serial();
            self.tabs.push(Tab::open(
                id,
                HistoryEntry::new(path, None),
                &self.theme(),
                serial,
            ));
            self.recover(id);
            first.get_or_insert(id);
        }
        match first {
            Some(id) if self.active.is_some() => self.leave_then(Go::Activate(id)),
            Some(id) => {
                self.active = Some(id);
                self.show_active(true)
            }
            None => Task::none(),
        }
    }

    pub(super) fn activate(&mut self, id: TabId) -> Task<Message> {
        if self.active == Some(id) {
            Task::none()
        } else {
            self.leave_then(Go::Activate(id))
        }
    }

    fn cycle(&mut self, forward: bool) -> Task<Message> {
        let count = self.tabs.len();
        let Some(index) = self.active.and_then(|id| self.tab_index(id)) else {
            return Task::none();
        };
        let next = if forward {
            (index + 1) % count
        } else {
            (index + count - 1) % count
        };
        self.activate(self.tabs[next].id)
    }

    pub(super) fn close(&mut self, id: TabId) -> Task<Message> {
        let Some(index) = self.tab_index(id) else {
            return Task::none();
        };
        self.tabs.remove(index);
        if self.dragging == Some(id) {
            self.dragging = None;
        }
        if self.tabs.is_empty() {
            self.refresh_waiting_drafts();
        }
        if self.active != Some(id) {
            return Task::none();
        }
        let neighbour = self.tabs.get(index).or_else(|| self.tabs.last());
        self.active = neighbour.map(|tab| tab.id);
        self.show_active(true)
    }

    fn drag_over(&mut self, id: TabId) {
        let Some(dragged) = self.dragging.filter(|&dragged| dragged != id) else {
            return;
        };
        if let (Some(from), Some(to)) = (self.tab_index(dragged), self.tab_index(id)) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to, tab);
        }
    }

    fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        let theme = self.theme();
        for tab in &mut self.tabs {
            if let super::tab::Content::Page(loaded) = &mut tab.content {
                loaded.page.set_theme(&theme);
            }
        }
    }

    fn open_external(&mut self, url: String) -> Task<Message> {
        self.status = Some(format!("以系統預設程式開啟：{url}"));
        let opened = url.clone();
        Task::perform(
            async move { open::that_detached(&opened).map_err(|error| error.to_string()) },
            move |result| Message::ExternalOpened(url.clone(), result),
        )
    }

    fn open_dialog(&self) -> Task<Message> {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("開啟 Markdown 檔案")
            .add_filter("Markdown", &MARKDOWN_EXTENSIONS)
            .add_filter("所有檔案", &["*"]);
        if let Some(tab) = self.active_tab() {
            dialog = dialog.set_directory(tab.base_dir());
        }
        Task::perform(
            async move {
                dialog
                    .pick_files()
                    .await
                    .unwrap_or_default()
                    .iter()
                    .map(|file| file.path().to_path_buf())
                    .collect()
            },
            Message::FilesChosen,
        )
    }
}
