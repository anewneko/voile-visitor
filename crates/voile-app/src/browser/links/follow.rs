use std::path::Path;
use std::sync::Arc;

use iced::Task;
use voile_core::library::{LibraryId, MoveRecord, moves_after};

use super::{LinkMessage, links};
use crate::browser::tab::TabId;
use crate::browser::watching::retry_soon;
use crate::browser::{Browser, Message};
use crate::i18n::links::Moving;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Moves {
    newest: i64,
    gone: Vec<MoveRecord>,
}

impl Browser {
    pub(in crate::browser) fn moved_away(
        &mut self,
        id: TabId,
        from: &Path,
        to: &Path,
    ) -> Task<Message> {
        let followed = self.follow_move(id, to);
        self.relocate_histories(from, to, false);
        if self.active == Some(id) {
            self.sync_address();
        }
        self.carry_draft(id, from);
        let path = to.display().to_string();
        self.status = Some(Moving::Followed { path }.into());
        let checked = self.check(to, 0);
        Task::batch([followed, checked, retry_soon(to.to_path_buf())])
    }

    pub(in crate::browser) fn relocate_histories(
        &mut self,
        from: &Path,
        to: &Path,
        keep_loaded_pages: bool,
    ) -> Vec<TabId> {
        self.relocate_bookmarks(from, to);
        let mut moved = Vec::new();
        for tab in &mut self.tabs {
            let keep_current = keep_loaded_pages && tab.content.loaded().is_some();
            let before = tab.path().to_path_buf();
            tab.history.relocate(from, to, keep_current);
            if let Some(loading) = &mut tab.loading {
                loading.history.relocate(from, to, false);
                loading.stale = true;
            }
            if tab.path() != before {
                moved.push(tab.id);
            }
        }
        if let Some(tab) = self.active_tab()
            && moved.contains(&tab.id)
        {
            self.address = tab.address();
        }
        moved
    }

    pub(in crate::browser) fn follow_moves(&mut self, library: &LibraryId) -> Task<Message> {
        let Some(registry) = self.libraries.registry() else {
            return Task::none();
        };
        let Some(entry) = registry.get(library) else {
            return Task::none();
        };
        let seen = self.links.moves_seen.get(library).copied().unwrap_or(0);
        let serial = self.links.next_serial();
        let (registry, entry) = (registry.clone(), entry.clone());
        let library = library.clone();
        self.disk.read(
            &registry.index_file(&entry),
            move || {
                let records = moves_after(&registry, &entry, 0).ok()?;
                let newest = records.last().map_or(0, |record| record.id);
                let seen = if newest < seen { 0 } else { seen };
                let fresh = records.into_iter().filter(|record| record.id > seen);
                let gone = fresh.filter(|record| !record.from.exists()).collect();
                Some(Moves { newest, gone })
            },
            move |moves| {
                links(LinkMessage::Moves(
                    library,
                    serial,
                    moves.flatten().map(Arc::new),
                ))
            },
        )
    }

    pub(super) fn follow_records(
        &mut self,
        library: LibraryId,
        serial: u64,
        moves: &Moves,
    ) -> Task<Message> {
        let latest = self.links.moves_serial.entry(library.clone()).or_default();
        if *latest > serial {
            return Task::none();
        }
        *latest = serial;
        let known = self.links.moves_seen.insert(library, moves.newest);
        let seen = known.filter(|seen| moves.newest >= *seen).unwrap_or(0);
        let mut tasks = Vec::new();
        for record in moves.gone.iter().filter(|record| record.id > seen) {
            for id in self.relocate_histories(&record.from, &record.to, true) {
                tasks.push(self.reload_tab(id));
            }
            tasks.push(self.check(&record.from, 0));
        }
        Task::batch(tasks)
    }

    fn carry_draft(&mut self, id: TabId, from: &Path) {
        let Some(loaded) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.content.loaded_mut())
        else {
            return;
        };
        if loaded.editor.is_modified() {
            loaded.draft_dirty = true;
            loaded.draft_left = Some(from.to_path_buf());
            self.persist(id);
        }
    }
}
