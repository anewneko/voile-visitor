use std::path::Path;

use iced::Task;
use voile_core::disk::PathKind;
use voile_core::link::{HistoryEntry, ScrollPosition, find_anchor};

use super::Pane;
use crate::browser::loading::Probe;
use crate::browser::{Browser, Go, Message};
use crate::i18n::common::Notice;

impl Browser {
    pub(super) fn pick(&mut self, pane: Pane, path: &Path, background: bool) -> Task<Message> {
        let background = background || self.modifiers.command();
        let anchor = match pane {
            Pane::Bookmarks => match self.bookmarks.list.get(path) {
                Some(bookmark) => bookmark.anchor.clone(),
                None => return Task::none(),
            },
            Pane::Visits => None,
        };
        self.probe(
            path,
            Probe::Document {
                path: path.to_path_buf(),
                anchor,
                background,
                listed: true,
            },
        )
    }

    pub(in crate::browser) fn open_if_present(
        &mut self,
        path: &Path,
        anchor: Option<String>,
        background: bool,
        kind: PathKind,
        listed: bool,
    ) -> Task<Message> {
        if kind == PathKind::File {
            return self.open_at_anchor(path, anchor, background);
        }
        if listed {
            self.bookmarks.missing.insert(path.to_path_buf());
        }
        let path = path.display().to_string();
        self.status = Some(Notice::DocumentGone { path }.into());
        Task::none()
    }

    pub(in crate::browser) fn open_at_anchor(
        &mut self,
        path: &Path,
        anchor: Option<String>,
        background: bool,
    ) -> Task<Message> {
        let opened = Notice::OpenedInBackground {
            path: path.display().to_string(),
        }
        .into();
        let existing = self.find_open(path);
        if let Some(tab) = existing.and_then(|id| self.tab_mut(id)) {
            let block = tab
                .content
                .loaded()
                .zip(anchor.as_deref())
                .and_then(|(loaded, anchor)| find_anchor(&loaded.document, anchor));
            if let Some(block) = block {
                tab.history.current_mut().position = Some(ScrollPosition { block, within: 0.0 });
                tab.arrive_at_block(block);
            }
            if let (Some(loading), Some(anchor)) = (&mut tab.loading, &anchor) {
                let entry = loading.history.current_mut();
                entry.anchor = Some(anchor.clone());
                entry.position = None;
            }
            let id = tab.id;
            if background {
                self.status = Some(opened);
                return Task::none();
            }
            self.dialog = None;
            return self.reveal_tab(id);
        }
        let entry = HistoryEntry::new(path.to_path_buf(), anchor);
        if background {
            let _ = self.insert_tab(entry);
            self.status = Some(opened);
            return Task::none();
        }
        self.dialog = None;
        if self.active.is_some() {
            return self.leave_then(Go::Push(entry));
        }
        let id = self.insert_tab(entry);
        self.activate(id)
    }
}
