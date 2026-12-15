use std::path::Path;

use iced::Task;
use voile_core::document::Document;
use voile_core::link::{HistoryEntry, ScrollPosition};
use voile_core::watch::same_path;

use crate::browser::{Browser, Go, Message};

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
        let entry = HistoryEntry {
            position: block_in_file(&path, first),
            ..HistoryEntry::new(path, None)
        };
        self.leave_then(Go::Push(entry))
    }

    pub(super) fn open_in_tab(
        &mut self,
        path: &Path,
        offset: usize,
        background: bool,
    ) -> Task<Message> {
        let existing = self
            .tabs
            .iter_mut()
            .find(|tab| tab.is_document() && same_path(tab.path(), path));
        let id = match existing {
            Some(tab) => {
                let position = match tab.content.loaded() {
                    Some(loaded) => block_at(&loaded.document, offset),
                    None => block_in_file(path, offset),
                };
                if position.is_some() {
                    tab.history.current_mut().position = position;
                }
                tab.id
            }
            None => self.insert_tab(HistoryEntry {
                position: block_in_file(path, offset),
                ..HistoryEntry::new(path.to_path_buf(), None)
            }),
        };
        if background {
            self.status = Some(format!("已在背景分頁開啟：{}", path.display()));
            return Task::none();
        }
        if self.active == Some(id) {
            return self.show_active(false);
        }
        self.activate(id)
    }
}

fn block_in_file(path: &Path, offset: usize) -> Option<ScrollPosition> {
    let document = Document::open(path).ok()?;
    block_at(&document, offset)
}

fn block_at(document: &Document, offset: usize) -> Option<ScrollPosition> {
    let block = document.block_at(offset)?;
    let index = document.index_of(block.id())?;
    Some(ScrollPosition {
        block: index,
        within: 0.0,
    })
}
