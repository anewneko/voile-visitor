use iced::Task;
use voile_core::session::{LibraryTabState, SearchTabState};

use super::SearchPage;
use crate::browser::tab::Tab;
use crate::browser::{Browser, Go, Message};

impl Browser {
    pub(super) fn open_search_tab(&mut self, text: String) -> Task<Message> {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.search_page().is_some()) {
            let id = tab.id;
            if let Some(page) = tab.search_page_mut() {
                page.input.clone_from(&text);
                page.text = text;
            }
            if self.active == Some(id) {
                return self.show_active(false);
            }
            return self.activate(id);
        }
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = self
            .active
            .and_then(|active| self.tab_index(active))
            .map_or(self.tabs.len(), |index| index + 1);
        self.tabs
            .insert(at, Tab::search(id, serial, SearchPage::new(text, None)));
        if self.active.is_some() {
            self.leave_then(Go::Activate(id))
        } else {
            self.active = Some(id);
            self.show_active(true)
        }
    }

    pub(in crate::browser) fn search_tab_state(&self) -> Option<SearchTabState> {
        let tab = self.tabs.iter().find(|tab| tab.search_page().is_some())?;
        let page = tab.search_page()?;
        Some(SearchTabState {
            position: self.tab_index(tab.id)?,
            active: self.active == Some(tab.id),
            text: page.text.clone(),
            library: page.library.clone(),
        })
    }

    pub(in crate::browser) fn restore_special_tabs(
        &mut self,
        library: Option<LibraryTabState>,
        search: Option<SearchTabState>,
    ) {
        let search_first = matches!(
            (&library, &search),
            (Some(library), Some(search)) if search.position < library.position
        );
        if search_first {
            self.restore_search_tab(search);
            self.restore_library_tab(library);
        } else {
            self.restore_library_tab(library);
            self.restore_search_tab(search);
        }
    }

    fn restore_search_tab(&mut self, state: Option<SearchTabState>) {
        let Some(state) = state else {
            return;
        };
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = state.position.min(self.tabs.len());
        let page = SearchPage::new(state.text, state.library);
        self.tabs.insert(at, Tab::search(id, serial, page));
        if state.active || self.active.is_none() {
            self.active = Some(id);
        }
    }
}
