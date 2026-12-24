use std::sync::Arc;

use iced::Task;
use voile_core::graph::{BrokenLink, broken_links};
use voile_core::library::LibraryId;

use super::{LinkMessage, links};
use crate::browser::dialog::Dialog;
use crate::browser::library::Status;
use crate::browser::search::in_background;
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::common::Common;

#[derive(Debug, Default)]
pub(super) struct BrokenList {
    requested: Option<u64>,
    pending: bool,
    pub(super) result: Option<Arc<Result<Vec<BrokenLink>, Phrase>>>,
}

impl Browser {
    pub(super) fn list_broken(&mut self) -> Task<Message> {
        if !self.is_showing(&Dialog::Library) {
            return Task::none();
        }
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        for entry in registry.entries() {
            let id = entry.id().clone();
            if !matches!(self.libraries.status(&id), Status::Ready { .. }) {
                continue;
            }
            let revision = self.links.revisions.get(&id).copied().unwrap_or_default();
            let list = self.links.lists.entry(id.clone()).or_default();
            if list.pending || list.requested == Some(revision) {
                continue;
            }
            list.requested = Some(revision);
            list.pending = true;
            let registry = registry.clone();
            let entry = entry.clone();
            tasks.push(Task::perform(
                in_background(move || broken_links(&registry, &entry).map_err(Phrase::from)),
                move |result| {
                    let result = result.unwrap_or_else(|| Err(Common::NoBackground.into()));
                    links(LinkMessage::Listed(id.clone(), revision, Arc::new(result)))
                },
            ));
        }
        Task::batch(tasks)
    }

    pub(super) fn listed(
        &mut self,
        library: &LibraryId,
        revision: u64,
        result: Arc<Result<Vec<BrokenLink>, Phrase>>,
    ) {
        let list = self.links.lists.entry(library.clone()).or_default();
        if list.requested == Some(revision) {
            list.pending = false;
        }
        list.result = Some(result);
    }

    pub(super) fn open_broken(
        &mut self,
        library: &LibraryId,
        index: usize,
        background: bool,
    ) -> Task<Message> {
        let background = background || self.middle_click || self.modifiers.command();
        let Some(link) = self
            .links
            .lists
            .get(library)
            .and_then(|list| list.result.as_deref())
            .and_then(|result| result.as_ref().ok())
            .and_then(|links| links.get(index))
        else {
            return Task::none();
        };
        let path = link.source.clone();
        let start = link.start;
        if !background {
            self.dialog = None;
        }
        self.open_in_tab(&path, start, background)
    }

    pub(in crate::browser) fn broken_result(
        &self,
        library: &LibraryId,
    ) -> Option<&Result<Vec<BrokenLink>, Phrase>> {
        self.links
            .lists
            .get(library)
            .and_then(|list| list.result.as_deref())
    }

    pub(super) fn is_listing(&self, library: &LibraryId) -> bool {
        self.links
            .lists
            .get(library)
            .is_some_and(|list| list.pending)
    }
}
