use iced::Task;
use voile_core::document::SourceRange;
use voile_core::link::{HistoryEntry, ScrollPosition};
use voile_core::search::find_terms;
use voile_core::watch::same_path;

use crate::browser::tab::TabId;
use crate::browser::{Browser, Message};

impl Browser {
    pub(super) fn open_hit(&mut self, index: usize, background: bool) -> Task<Message> {
        let Some(page) = self.search_page() else {
            return Task::none();
        };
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
        let existing = self
            .tabs
            .iter()
            .find(|tab| tab.is_document() && same_path(tab.path(), &path))
            .map(|tab| tab.id);
        let id = existing.unwrap_or_else(|| self.insert_tab(HistoryEntry::new(path.clone(), None)));
        self.focus_hit(id, &terms, first);
        if background {
            self.status = Some(format!("已在背景分頁開啟：{}", path.display()));
            return Task::none();
        }
        self.activate(id)
    }

    fn focus_hit(&mut self, id: TabId, terms: &[String], first: Option<SourceRange>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let Some(loaded) = tab.content.loaded_mut() else {
            return;
        };
        let found = find_terms(loaded.document.source(), terms);
        let Some(target) = nearest(&found, first) else {
            return;
        };
        let document = &loaded.document;
        let block = document
            .block_at(target.start)
            .and_then(|block| document.index_of(block.id()));
        if let Some(block) = block {
            tab.history.current_mut().position = Some(ScrollPosition { block, within: 0.0 });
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
