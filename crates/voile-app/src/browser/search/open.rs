use iced::Task;
use voile_core::document::SourceRange;
use voile_core::link::{HistoryEntry, ScrollPosition};
use voile_core::search::find_terms;

use crate::browser::loading::Arrival;
use crate::browser::tab::TabId;
use crate::browser::{Browser, Message};
use crate::i18n::common::Notice;
use crate::render::MarkTarget;

impl Browser {
    pub(super) fn open_hit(&mut self, index: usize, background: bool) -> Task<Message> {
        let page = self.search_page();
        let Some(hit) = page
            .results
            .as_ref()
            .and_then(|results| results.hits.get(index))
        else {
            return Task::none();
        };
        let path = hit.document.path.clone();
        let first = hit.first;
        let terms = page.terms();
        let existing = self.find_open(&path);
        let id = existing.unwrap_or_else(|| self.insert_tab(HistoryEntry::new(path.clone(), None)));
        self.focus_hit(id, &terms, first);
        if background {
            self.status = Some(
                Notice::OpenedInBackground {
                    path: path.display().to_string(),
                }
                .into(),
            );
            return Task::none();
        }
        self.dialog = None;
        self.reveal_tab(id)
    }

    pub(in crate::browser) fn focus_hit(
        &mut self,
        id: TabId,
        terms: &[String],
        first: Option<SourceRange>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if let Some(loading) = &mut tab.loading {
            loading.arrival = Arrival::Hit {
                terms: terms.to_vec(),
                first,
            };
            return;
        }
        let Some(loaded) = tab.content.loaded_mut() else {
            return;
        };
        let found = find_terms(loaded.document.source(), terms);
        let Some(target) = nearest(&found, first) else {
            return;
        };
        let current = MarkTarget::locate(&loaded.document, terms, target);
        loaded.page.set_marks(terms, current);
        if let Some(MarkTarget { block, .. }) = current {
            tab.history.current_mut().position = Some(ScrollPosition { block, within: 0.0 });
            tab.arrive_at_block(block);
        }
    }
}

fn nearest(found: &[SourceRange], first: Option<SourceRange>) -> Option<SourceRange> {
    let Some(first) = first else {
        return found.first().copied();
    };
    found
        .iter()
        .copied()
        .min_by_key(|range| range.start.abs_diff(first.start))
}

impl Browser {
    pub(in crate::browser) fn clear_active_marks(&mut self) {
        if let Some(loaded) = self
            .active_tab_mut()
            .and_then(|tab| tab.content.loaded_mut())
        {
            loaded.page.clear_marks();
        }
    }
}
