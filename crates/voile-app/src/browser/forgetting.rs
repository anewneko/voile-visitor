use std::path::Path;

use super::drafting::{Stored, done};
use super::tab::TabId;
use super::{Browser, Message};
use crate::i18n::Phrase;

impl Browser {
    pub(super) fn forget_draft(&mut self, path: &Path, except: TabId, exposed: Option<usize>) {
        if let Some(store) = self.drafts.clone() {
            let target = path.to_path_buf();
            let task = self.disk.write(
                path,
                move || store.remove(&target).map_err(Phrase::from),
                move |result| {
                    let result = done(result);
                    Message::Stored(Stored::Forgotten { exposed, result })
                },
            );
            self.defer(task);
        }
        self.rewrite_shared_draft(path, except);
    }

    pub(super) fn rewrite_shared_draft(&mut self, path: &Path, except: TabId) {
        let others: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|tab| tab.id != except && tab.path() == path && tab.is_modified())
            .map(|tab| tab.id)
            .collect();
        for other in others {
            self.mark_dirty(other);
            self.persist(other);
        }
    }

    pub(super) fn mark_dirty(&mut self, id: TabId) {
        if let Some((_, loaded)) = self.loaded_tab_mut(id) {
            loaded.draft_dirty = true;
        }
    }

    pub(super) fn refresh_waiting_drafts(&mut self) {
        let ticket = self.new_serial();
        self.drafts_listed = ticket;
        let Some(store) = self.drafts.clone() else {
            self.waiting_drafts.clear();
            return;
        };
        let folder = store.dir().to_path_buf();
        let task = self.disk.read(
            &folder,
            move || {
                let drafts = store.list().unwrap_or_default();
                drafts.into_iter().map(|draft| draft.path).collect()
            },
            move |paths| {
                let paths = paths.unwrap_or_default();
                Message::Stored(Stored::WaitingDrafts(ticket, paths))
            },
        );
        self.defer(task);
    }
}
