use iced::Task;
use voile_core::session::{BookmarkTabState, LibraryTabState, OutlineTabState, SearchTabState};

use super::SearchPage;
use crate::browser::tab::Tab;
use crate::browser::{Browser, Go, Message};

enum Special {
    Library(LibraryTabState),
    Search(SearchTabState),
    Bookmarks(BookmarkTabState),
    Outline(OutlineTabState),
}

impl Browser {
    pub(super) fn open_search_tab(&mut self, text: String, tags: Vec<String>) -> Task<Message> {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.search_page().is_some()) {
            let id = tab.id;
            if let Some(page) = tab.search_page_mut() {
                page.input.clone_from(&text);
                page.text = text;
                page.tags = tags;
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
        let page = SearchPage {
            tags,
            ..SearchPage::new(text, None)
        };
        self.tabs.insert(at, Tab::search(id, serial, page));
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
            tags: page.tags.clone(),
            archived: page.include_archived,
        })
    }

    pub(in crate::browser) fn restore_special_tabs(
        &mut self,
        library: Option<LibraryTabState>,
        search: Option<SearchTabState>,
        bookmarks: Option<BookmarkTabState>,
        outline: Option<OutlineTabState>,
    ) {
        let mut specials: Vec<(usize, Special)> = Vec::new();
        specials.extend(library.map(|state| (state.position, Special::Library(state))));
        specials.extend(search.map(|state| (state.position, Special::Search(state))));
        specials.extend(bookmarks.map(|state| (state.position, Special::Bookmarks(state))));
        specials.extend(outline.map(|state| (state.position, Special::Outline(state))));
        specials.sort_by_key(|(position, _)| *position);
        for (_, special) in specials {
            match special {
                Special::Library(state) => self.restore_library_tab(Some(state)),
                Special::Search(state) => self.restore_search_tab(Some(state)),
                Special::Bookmarks(state) => self.restore_bookmark_tab(state),
                Special::Outline(state) => self.restore_outline_tab(state),
            }
        }
    }

    fn restore_search_tab(&mut self, state: Option<SearchTabState>) {
        let Some(state) = state else {
            return;
        };
        let id = self.new_tab_id();
        let serial = self.new_serial();
        let at = state.position.min(self.tabs.len());
        let page = SearchPage {
            tags: state.tags,
            include_archived: state.archived,
            ..SearchPage::new(state.text, state.library)
        };
        self.tabs.insert(at, Tab::search(id, serial, page));
        if state.active || self.active.is_none() {
            self.active = Some(id);
        }
    }
}
