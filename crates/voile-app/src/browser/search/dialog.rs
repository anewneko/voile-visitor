use iced::Task;
use iced::widget::Id;
use iced::widget::operation::{self, AbsoluteOffset};
use voile_core::library::LibraryId;
use voile_core::session::SearchDialogState;

use super::SearchPage;
use crate::browser::dialog::Dialog;
use crate::browser::tab::Tab;
use crate::browser::{Browser, Message};

pub(in crate::browser) fn results_id() -> Id {
    Id::new("search-results")
}

pub(super) fn input_id() -> Id {
    Id::new("search-input")
}

impl Browser {
    pub(super) fn open_search_dialog(&mut self, text: String, tags: Vec<String>) -> Task<Message> {
        let page = self.search_page_mut();
        page.input.clone_from(&text);
        page.text = text;
        page.tags = tags;
        page.scroll = 0.0;
        self.address = self.active_tab().map_or_else(String::new, Tab::address);
        let shown = self.show_dialog(Dialog::Search);
        Task::batch([shown, scroll_results(0.0)])
    }

    pub(super) fn show_search_dialog(&mut self) -> Task<Message> {
        let scroll = self.search_page().scroll;
        let shown = self.show_dialog(Dialog::Search);
        let searched = self.run_search();
        Task::batch([shown, searched, scroll_results(scroll)])
    }

    pub(super) fn show_search_in(&mut self, id: &LibraryId) -> Task<Message> {
        let registry = self.libraries.registry();
        let Some(library) = registry.and_then(|registry| registry.get(id)) else {
            return Task::none();
        };
        let root = library.root().to_path_buf();
        let page = self.search_page_mut();
        page.library = Some(root);
        page.scroll = 0.0;
        self.show_search_dialog()
            .chain(operation::focus(input_id()))
    }

    pub(in crate::browser) fn search_state(&self) -> Option<SearchDialogState> {
        let page = self.search_page();
        let state = SearchDialogState {
            text: page.text.clone(),
            library: page.library.clone(),
            tags: page.tags.clone(),
            archived: page.include_archived,
        };
        (state != SearchDialogState::default()).then_some(state)
    }

    pub(in crate::browser) fn restore_search(&mut self, state: Option<SearchDialogState>) {
        let Some(state) = state else {
            return;
        };
        self.searches.page = SearchPage {
            tags: state.tags,
            include_archived: state.archived,
            ..SearchPage::new(state.text, state.library)
        };
    }
}

fn scroll_results(y: f32) -> Task<Message> {
    operation::scroll_to(results_id(), AbsoluteOffset { x: 0.0, y })
}
