use iced::Task;
use voile_core::session::LibraryTabState;

use crate::browser::tab::Tab;
use crate::browser::{Browser, Go, Message};

impl Browser {
    pub(in crate::browser) fn open_library_tab(&mut self) -> Task<Message> {
        if let Some(id) = self.library_tab().map(|tab| tab.id) {
            return self.activate(id);
        }
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = self
            .active
            .and_then(|active| self.tab_index(active))
            .map_or(self.tabs.len(), |index| index + 1);
        self.tabs.insert(at, Tab::library(id, serial));
        if self.active.is_some() {
            self.leave_then(Go::Activate(id))
        } else {
            self.active = Some(id);
            self.show_active(true)
        }
    }

    pub(in crate::browser) fn active_document(&self) -> Option<&Tab> {
        self.active_tab().filter(|tab| !tab.is_library())
    }

    pub(in crate::browser) fn library_tab_state(&self) -> Option<LibraryTabState> {
        let tab = self.library_tab()?;
        Some(LibraryTabState {
            position: self.tab_index(tab.id)?,
            active: self.active == Some(tab.id),
        })
    }

    pub(in crate::browser) fn restore_library_tab(&mut self, state: Option<LibraryTabState>) {
        let Some(state) = state else {
            return;
        };
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = state.position.min(self.tabs.len());
        self.tabs.insert(at, Tab::library(id, serial));
        if state.active || self.active.is_none() {
            self.active = Some(id);
        }
    }

    fn library_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.is_library())
    }
}
