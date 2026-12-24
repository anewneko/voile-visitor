use std::path::{Path, PathBuf};

use iced::Task;
use voile_core::library::{LibraryId, find_move, moves_after};

use crate::browser::tab::TabId;
use crate::browser::{Browser, Message};
use crate::i18n::links::Moving;

impl Browser {
    pub(in crate::browser) fn moved_away(&mut self, id: TabId, from: &Path) -> Option<PathBuf> {
        let registry = self.libraries.registry()?;
        let loaded = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.content.loaded())?;
        let unsaved = loaded.editor.is_modified();
        let record = find_move(registry, from, loaded.base).ok().flatten()?;
        if !record.to.exists() {
            return None;
        }
        self.follow_move(id, &record.to);
        self.relocate_histories(from, &record.to, false);
        if let Some(tab) = self.active_tab()
            && tab.id == id
        {
            self.address = tab.address();
        }
        if unsaved {
            self.carry_draft(id, from);
        }
        self.status = Some(
            Moving::Followed {
                path: record.to.display().to_string(),
            }
            .into(),
        );
        Some(record.to)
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
        let Ok(records) = moves_after(registry, entry, 0) else {
            return Task::none();
        };
        let newest = records.last().map_or(0, |record| record.id);
        let seen = self.links.moves_seen.get(library).copied().unwrap_or(0);
        let seen = if newest < seen { 0 } else { seen };
        self.links.moves_seen.insert(library.clone(), newest);
        let mut tasks = Vec::new();
        for record in records {
            if record.id <= seen || record.from.exists() {
                continue;
            }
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
        loaded.draft_dirty = true;
        if self.persist(id).is_ok()
            && let Some(store) = &self.drafts
        {
            let _ = store.remove(from);
        }
    }
}
