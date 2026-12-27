use std::path::Path;

use iced::Task;
use voile_core::link::HistoryEntry;

use crate::browser::loading::Arrival;
use crate::browser::{Browser, Go, Message};
use crate::i18n::common::Notice;

impl Browser {
    pub(super) fn open_backlink(&mut self, index: usize) -> Task<Message> {
        let background = self.middle_click || self.modifiers.command();
        let Some(id) = self.active_document().map(|tab| tab.id) else {
            return Task::none();
        };
        let Some(backlink) = self
            .shown_backlinks(id)
            .and_then(|shown| shown.backlinks.as_ref().ok())
            .and_then(Option::as_ref)
            .and_then(|list| list.get(index))
        else {
            return Task::none();
        };
        let path = backlink.document.path.clone();
        let first = backlink.first;
        if background {
            return self.open_in_tab(&path, first, true);
        }
        self.leave_then(Go::PushAt(HistoryEntry::new(path, None), first))
    }

    pub(super) fn open_in_tab(
        &mut self,
        path: &Path,
        offset: usize,
        background: bool,
    ) -> Task<Message> {
        let existing = self.find_open(path);
        let id = match existing.and_then(|id| self.tab_mut(id)) {
            Some(tab) => {
                match &mut tab.loading {
                    Some(loading) => loading.arrival = Arrival::Offset(offset),
                    None => tab.place_at(offset),
                }
                tab.id
            }
            None => self.insert_tab_with(
                HistoryEntry::new(path.to_path_buf(), None),
                Arrival::Offset(offset),
            ),
        };
        if background {
            self.status = Some(
                Notice::OpenedInBackground {
                    path: path.display().to_string(),
                }
                .into(),
            );
            return Task::none();
        }
        self.reveal_tab(id)
    }
}
