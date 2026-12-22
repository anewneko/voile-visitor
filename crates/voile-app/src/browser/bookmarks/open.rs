use std::path::Path;

use iced::Task;
use voile_core::link::{HistoryEntry, ScrollPosition, find_anchor};
use voile_core::watch::same_path;

use super::Pane;
use crate::browser::{Browser, Go, Message};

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
        if !path.is_file() {
            self.bookmarks.missing.insert(path.to_path_buf());
            self.status = Some(format!(
                "找不到這份文件，可能已被移動、改名或刪除：{}",
                path.display()
            ));
            return Task::none();
        }
        self.open_at_anchor(path, anchor, background)
    }

    pub(in crate::browser) fn open_at_anchor(
        &mut self,
        path: &Path,
        anchor: Option<String>,
        background: bool,
    ) -> Task<Message> {
        let existing = self
            .tabs
            .iter_mut()
            .find(|tab| tab.is_document() && same_path(tab.path(), path));
        if let Some(tab) = existing {
            let block = tab
                .content
                .loaded()
                .zip(anchor.as_deref())
                .and_then(|(loaded, anchor)| find_anchor(&loaded.document, anchor));
            if let Some(block) = block {
                tab.history.current_mut().position = Some(ScrollPosition { block, within: 0.0 });
            }
            let id = tab.id;
            if background {
                self.status = Some(format!("已在背景分頁開啟：{}", path.display()));
                return Task::none();
            }
            self.dialog = None;
            if self.active == Some(id) {
                return self.show_active(false);
            }
            return self.activate(id);
        }
        let entry = HistoryEntry::new(path.to_path_buf(), anchor);
        if background {
            let _ = self.insert_tab(entry);
            self.status = Some(format!("已在背景分頁開啟：{}", path.display()));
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
