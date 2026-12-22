use iced::Task;
use voile_core::session::BookmarkTabState;

use super::Pane;
use crate::browser::tab::{Content, Tab};
use crate::browser::{Browser, Go, Message};

impl Browser {
    pub(super) fn open_bookmark_tab(&mut self, pane: Pane) -> Task<Message> {
        if let Some(id) = self.bookmark_tab().map(|tab| tab.id) {
            self.show_pane(pane);
            if self.active == Some(id) {
                return Task::none();
            }
            return self.activate(id);
        }
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = self
            .active
            .and_then(|active| self.tab_index(active))
            .map_or(self.tabs.len(), |index| index + 1);
        self.tabs.insert(at, Tab::bookmarks(id, serial, pane));
        self.bookmarks.confirm_clear = false;
        if self.active.is_some() {
            self.leave_then(Go::Activate(id))
        } else {
            self.active = Some(id);
            self.show_active(true)
        }
    }

    pub(in crate::browser) fn bookmark_tab_state(&self) -> Option<BookmarkTabState> {
        let tab = self.bookmark_tab()?;
        Some(BookmarkTabState {
            position: self.tab_index(tab.id)?,
            active: self.active == Some(tab.id),
            visits: matches!(tab.content, Content::Bookmarks(Pane::Visits)),
        })
    }

    pub(in crate::browser) fn restore_bookmark_tab(&mut self, state: BookmarkTabState) {
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = state.position.min(self.tabs.len());
        let pane = if state.visits {
            Pane::Visits
        } else {
            Pane::Bookmarks
        };
        self.tabs.insert(at, Tab::bookmarks(id, serial, pane));
        if state.active || self.active.is_none() {
            self.active = Some(id);
        }
    }

    fn bookmark_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.is_bookmarks())
    }
}
