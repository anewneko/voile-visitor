use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::operation;
use voile_core::link::{History, HistoryEntry, MARKDOWN_EXTENSIONS, normalize};
use voile_core::watch::same_path;

use super::loading::Arrival;
use super::tab::{Tab, TabId};
use super::{Browser, Go, Message};
use crate::i18n::window::FilePicker;

impl Browser {
    pub(super) fn open_tab(&mut self, entry: HistoryEntry, activate: bool) -> Task<Message> {
        let id = self.insert_tab(entry);
        match (activate, self.active) {
            (false, Some(_)) => Task::none(),
            (true, Some(_)) => self.leave_then(Go::Activate(id)),
            (_, None) => {
                self.active = Some(id);
                self.show_active(true)
            }
        }
    }

    pub(super) fn insert_tab(&mut self, entry: HistoryEntry) -> TabId {
        self.insert_tab_with(entry, Arrival::Plain)
    }

    pub(super) fn insert_tab_with(&mut self, entry: HistoryEntry, arrival: Arrival) -> TabId {
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let tab = Tab::waiting(id, History::new(entry), serial);
        let at = self
            .active
            .and_then(|active| self.tab_index(active))
            .map_or(self.tabs.len(), |index| index + 1);
        self.load_new_tab(tab, at, arrival)
    }

    pub(super) fn new_tab(&mut self) -> Task<Message> {
        let id = self.new_tab_id();
        let serial = self.new_serial();
        self.tabs.push(Tab::blank(id, serial));
        let shown = if self.active.is_some() {
            self.leave_then(Go::Activate(id))
        } else {
            self.active = Some(id);
            self.show_active(true)
        };
        shown.chain(operation::focus(Self::address_id()))
    }

    pub(super) fn active_is_blank(&self) -> bool {
        self.active_tab().is_some_and(Tab::is_blank)
    }

    pub(crate) fn open_paths(&mut self, paths: &[PathBuf]) -> Task<Message> {
        if let Some((first, rest)) = paths.split_first()
            && self.active_is_blank()
        {
            self.add_tabs(rest);
            let entry = HistoryEntry::new(absolute_path(first), None);
            return self.leave_then(Go::Push(entry));
        }
        match self.add_tabs(paths) {
            Some(id) if self.active.is_some() => self.leave_then(Go::Activate(id)),
            Some(id) => {
                self.active = Some(id);
                self.show_active(true)
            }
            None => Task::none(),
        }
    }

    pub(super) fn place_paths(&mut self, paths: &[PathBuf]) -> Option<TabId> {
        let mut fresh: Vec<PathBuf> = Vec::new();
        let mut existing = None;
        for path in paths {
            let path = absolute_path(path);
            match self.tabs.iter().find(|tab| same_path(tab.path(), &path)) {
                Some(tab) => {
                    existing.get_or_insert(tab.id);
                }
                None if fresh.iter().any(|seen| same_path(seen, &path)) => {}
                None => fresh.push(path),
            }
        }
        self.add_tabs(&fresh).or(existing)
    }

    pub(super) fn add_tabs(&mut self, paths: &[PathBuf]) -> Option<TabId> {
        let mut first = None;
        for path in paths {
            let path = absolute_path(path);
            let id = self.new_tab_id();
            let serial = self.new_serial();
            let history = History::new(HistoryEntry::new(path, None));
            let tab = Tab::waiting(id, history, serial);
            let _ = self.load_new_tab(tab, self.tabs.len(), Arrival::Plain);
            first.get_or_insert(id);
        }
        first
    }

    pub(super) fn activate(&mut self, id: TabId) -> Task<Message> {
        if self.active == Some(id) {
            Task::none()
        } else if self.is_shown(id) {
            self.switch_half()
        } else {
            self.leave_then(Go::Activate(id))
        }
    }

    pub(super) fn reveal_tab(&mut self, id: TabId) -> Task<Message> {
        if !self.is_shown(id) {
            return self.activate(id);
        }
        let focused = if self.active == Some(id) {
            Task::none()
        } else {
            self.switch_half()
        };
        Task::batch([focused, self.show_active(false)])
    }

    pub(super) fn find_open(&self, path: &Path) -> Option<TabId> {
        let opened = |tab: &&Tab| tab.is_document() && same_path(tab.path(), path);
        let shown = self.split_tabs().into_iter().flatten();
        shown
            .filter_map(|id| self.tab(id))
            .find(opened)
            .or_else(|| self.tabs.iter().find(opened))
            .map(|tab| tab.id)
    }

    pub(super) fn cycle(&mut self, forward: bool) -> Task<Message> {
        let count = self.tabs.len();
        let Some(index) = self.active.and_then(|id| self.tab_index(id)) else {
            return Task::none();
        };
        let other = self.split.map(|split| split.other);
        let next = (1..count)
            .map(|step| if forward { step } else { count - step })
            .map(|step| self.tabs[(index + step) % count].id)
            .find(|id| Some(*id) != other);
        next.map_or_else(Task::none, |id| self.activate(id))
    }

    pub(super) fn drag_over(&mut self, id: TabId) {
        let Some(dragged) = self.dragging.filter(|&dragged| dragged != id) else {
            return;
        };
        if let (Some(from), Some(to)) = (self.tab_index(dragged), self.tab_index(id)) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to, tab);
        }
    }

    pub(super) fn open_dialog(&self) -> Task<Message> {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(FilePicker::Title.to_string())
            .add_filter("Markdown", &MARKDOWN_EXTENSIONS)
            .add_filter(FilePicker::Text.to_string(), &["txt"])
            .add_filter(FilePicker::All.to_string(), &["*"]);
        if let Some(tab) = self.active_document() {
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

pub(super) fn absolute_path(path: &Path) -> PathBuf {
    normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}
