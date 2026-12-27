use iced::advanced::widget::operation::{Focusable, Outcome};
use iced::advanced::widget::{self, Operation};
use iced::widget::{Id, operation};
use iced::{Rectangle, Task};

use super::drafting::Stored;
use super::find;
use super::imaging::ImageMessage;
use super::links::LinkMessage;
use super::menu::MenuMessage;
use super::outline::{self, OutlineMessage};
use super::search::SearchMessage;
use super::settings::SettingsMessage;
use super::sidebar::SidebarMessage;
use super::tab::TabId;
use super::tagging::{self, TagMessage};
use super::{Browser, Go, Message};
use crate::editor;
use crate::i18n::window::Notice;
use crate::render;

impl Browser {
    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.status.clone();
        self.disk.begin_update();
        let (message, focused) = self.enter_half(message);
        self.before_images(&message);
        let task = self.route(message);
        self.sync_source();
        let checked = self.sync_links();
        self.track_reading();
        self.reveal_in_sidebar();
        self.sync_chosen();
        self.sync_find();
        self.sync_completion();
        self.sync_tag_picker();
        let pictured = self.sync_images();
        let deferred = self.take_deferred();
        Task::batch([
            focused,
            task,
            checked,
            pictured,
            deferred,
            self.track_status(before.as_ref()),
        ])
    }

    fn route(&mut self, message: Message) -> Task<Message> {
        if let Message::Session(message) = message {
            return self.session(message);
        }
        if let Message::Stored(stored @ Stored::WaitingDrafts(..)) = message {
            return self.stored(stored);
        }
        if !matches!(
            message,
            Message::ModifiersChanged(_)
                | Message::MiddleClick(_)
                | Message::TabHovered(_)
                | Message::Menu(MenuMessage::Highlight(_))
                | Message::StatusExpired(_)
                | Message::CopyExpired(_)
                | Message::Stored(_)
                | Message::Loading(_)
                | Message::Links(LinkMessage::Checked(..) | LinkMessage::Listed(..))
                | Message::Tagging(TagMessage::Listed(..))
                | Message::Sidebar(SidebarMessage::Listed(..) | SidebarMessage::Vanished)
                | Message::Images(
                    ImageMessage::Loaded(..)
                        | ImageMessage::Measured(..)
                        | ImageMessage::Changed(_)
                )
                | Message::Outline(OutlineMessage::Listed(..))
                | Message::Search(SearchMessage::Scrolled(_))
                | Message::Settings(
                    SettingsMessage::CacheMeasured(_) | SettingsMessage::CacheCleared(_)
                )
        ) {
            self.session.unpin();
        }
        let task = self.dispatch(message);
        Task::batch([task, self.schedule_session()])
    }

    pub(super) fn dispatch(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Page(render::Message::LinkClicked(raw)) => self.follow_link(&raw),
            Message::Page(render::Message::LoadImage(src)) => self.load_image(&src),
            Message::Page(render::Message::Select(selection)) => self.select(selection),
            Message::Page(render::Message::ToggleTask { block, at }) => self.toggle_task(block, at),
            Message::Page(render::Message::CopyCode(key)) => self.copy_code(key),
            Message::CopyKey => self.copy_key(),
            Message::Mark(message) => self.mark(message),
            Message::SelectAllKey => self.select_all_key(),
            Message::Editor(message) => self.edit(message),
            Message::UndoKey { redo } => {
                let message = if redo {
                    editor::Message::Redo
                } else {
                    editor::Message::Undo
                };
                let message = Message::Editor(message);
                unless_typing(move || Task::done(message.clone()))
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
                self.completion.close();
                Task::none()
            }
            Message::AddressSubmitted => {
                self.completion.close();
                self.submit_address()
            }
            Message::FocusAddress => operation::focus(Self::address_id())
                .chain(operation::select_all(Self::address_id())),
            Message::OpenDialog => self.open_dialog(),
            Message::NewTab => self.new_tab(),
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
            Message::CloseTabs(ids) => self.close_keeping_drafts(&ids),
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
                    self.status = Some(Notice::ExternalFailed { url, error }.into());
                }
                Task::none()
            }
            Message::Escape if self.organizer.context_open() => {
                self.organizer.close_context();
                Task::none()
            }
            Message::Escape if self.tab_menu.is_open() => {
                self.tab_menu.close();
                Task::none()
            }
            Message::Escape if self.sidebar.menu.is_open() => {
                self.sidebar.menu.close();
                Task::none()
            }
            Message::Escape if self.tagging.is_open() => self.escape_picker(),
            Message::Escape if self.menu => {
                self.menu = false;
                Task::none()
            }
            Message::Escape if self.dialog.is_some() => self.close_dialog(),
            Message::Escape if self.completion.is_open() => {
                self.completion.close();
                Task::none()
            }
            message @ (Message::Save
            | Message::Prompt(..)
            | Message::Escape
            | Message::EscapeFrom { .. }
            | Message::DraftDue) => self.saving(&message),
            Message::Stored(stored) => self.stored(stored),
            Message::Loading(message) => self.loading(message),
            Message::CloseRequested => self.capture_session(true),
            Message::Session(message) => self.session(message),
            Message::Watch(event) => self.watching(event),
            Message::HandedOver(paths) => self.handed_over(&paths),
            Message::Library(message) => self.library(message),
            Message::Search(message) => self.search(message),
            Message::StatusExpired(serial) => {
                self.expire_status(serial);
                Task::none()
            }
            Message::CopyExpired(serial) => {
                self.expire_copied(serial);
                Task::none()
            }
            Message::ToggleLock => self
                .active
                .map_or_else(Task::none, |id| self.toggle_lock(id)),
            Message::SetMode(mode) => self
                .active
                .map_or_else(Task::none, |id| self.request_mode(id, mode)),
            Message::Links(message) => self.links(message),
            Message::Tagging(message) => self.tagging(message),
            Message::Bookmarks(message) => self.bookmarking(message),
            Message::Sidebar(message) => self.sidebar(message),
            Message::Shortcut(message) => self.shortcut(*message),
            Message::Menu(message) => self.menu(message),
            Message::TabMenu(message) => self.tab_menu(message),
            Message::Settings(message) => self.settings(message),
            Message::CloseDialog => self.close_dialog(),
            Message::Find(message) => self.find(message),
            Message::Images(message) => self.imaging(message),
            Message::Outline(message) => self.outlining(message),
            Message::Zoom(message) => self.zoom(message),
            Message::Organize(message) => self.organize(message),
            Message::Completion(message) => self.completing(message),
            Message::Create(message) => self.creating(message),
            Message::Rename(message) => self.renaming(message),
            Message::Delete(message) => self.deleting(message),
            Message::Split(message) => self.splitting(message),
            Message::On(id, message) => self.on_tab(id, *message),
        }
    }

    pub(super) fn edit(&mut self, message: editor::Message) -> Task<Message> {
        self.active
            .map_or_else(Task::none, |id| self.edit_in(id, message))
    }

    pub(super) fn edit_in(&mut self, id: TabId, message: editor::Message) -> Task<Message> {
        if self.refuses_edit(id, &message) {
            return Task::none();
        }
        let wrap = self.editor_message(id);
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        let Some(loaded) = tab
            .content
            .loaded_mut()
            .filter(|loaded| loaded.prompt.is_none())
        else {
            return Task::none();
        };
        if matches!(
            message,
            editor::Message::Open { .. } | editor::Message::OpenEmpty
        ) {
            tab.find.hide();
            loaded.page.clear_marks();
            loaded.page.set_selection(None);
        }
        let (task, changed) = loaded
            .editor
            .update(&mut loaded.document, &mut loaded.page, message);
        loaded.draft_dirty |= changed;
        let task = task.map(wrap);
        if changed {
            Task::batch([task, self.schedule_draft()])
        } else {
            task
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
}

pub(super) fn unless_typing(task: impl Fn() -> Task<Message> + Send + 'static) -> Task<Message> {
    widget::operate(Typing {
        found: false,
        editor: false,
    })
    .then(move |typing| if typing { Task::none() } else { task() })
}

pub(super) fn unless_editor_focused(
    task: impl Fn() -> Task<Message> + Send + 'static,
) -> Task<Message> {
    widget::operate(Typing {
        found: false,
        editor: true,
    })
    .then(move |typing| if typing { Task::none() } else { task() })
}

pub(super) fn when_focused(task: impl Fn(bool) -> Task<Message> + Send + 'static) -> Task<Message> {
    widget::operate(AnyFocus(false)).then(task)
}

struct AnyFocus(bool);

impl Operation<bool> for AnyFocus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.0 |= state.is_focused();
    }

    fn finish(&self) -> Outcome<bool> {
        Outcome::Some(self.0)
    }
}

struct Typing {
    found: bool,
    editor: bool,
}

impl Operation<bool> for Typing {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        let input = id.is_some_and(|id| {
            if self.editor {
                return *id == Id::new(editor::EDITOR_ID);
            }
            *id == Browser::address_id()
                || *id == tagging::input_id()
                || *id == find::input_id()
                || *id == outline::input_id()
                || super::batch::is_input(id)
        });
        self.found |= input && state.is_focused();
    }

    fn finish(&self) -> Outcome<bool> {
        Outcome::Some(self.found)
    }
}
