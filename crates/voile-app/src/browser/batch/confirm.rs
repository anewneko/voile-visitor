use std::path::{Path, PathBuf};

use voile_core::batch::TagChange;
use voile_core::draft::ContentHash;
use voile_core::watch::same_path;

use super::Action;
use crate::browser::Browser;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Work {
    Tags(TagChange),
    Replace {
        find: String,
        with: String,
        targets: Vec<(PathBuf, ContentHash)>,
        occurrences: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pending {
    pub(crate) action: Action,
    pub(crate) work: Work,
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) held: usize,
}

impl Pending {
    pub(crate) fn tags(action: Action, change: TagChange, paths: Vec<PathBuf>) -> Self {
        Self {
            action,
            work: Work::Tags(change),
            paths,
            held: 0,
        }
    }

    pub(crate) fn question(&self) -> String {
        let count = self.paths.len();
        match &self.work {
            Work::Tags(TagChange::Add(tags)) => {
                format!("對 {count} 份文件加上標籤「{}」？", tags.join("、"))
            }
            Work::Tags(TagChange::Remove(tags)) => {
                format!("從 {count} 份文件移除標籤「{}」？", tags.join("、"))
            }
            Work::Tags(TagChange::Archive) => format!("將 {count} 份文件歸檔？"),
            Work::Tags(TagChange::Unarchive) => format!("將 {count} 份文件取消歸檔？"),
            Work::Replace {
                find,
                with,
                occurrences,
                ..
            } => {
                format!("在 {count} 份文件中把「{find}」取代為「{with}」（共 {occurrences} 處）？")
            }
        }
    }
}

impl Browser {
    pub(super) fn ask_batch(&mut self, mut pending: Pending) {
        if pending.paths.is_empty() {
            return;
        }
        pending.held = pending
            .paths
            .iter()
            .filter(|path| self.holds_changes(path))
            .count();
        if let Some(page) = self.search_page_mut() {
            page.batch.pending = Some(pending);
        }
    }

    pub(in crate::browser) fn holds_changes(&self, path: &Path) -> bool {
        let modified = self
            .tabs
            .iter()
            .any(|tab| tab.is_document() && same_path(tab.path(), path) && tab.is_modified());
        modified
            || self
                .drafts
                .as_ref()
                .is_some_and(|store| matches!(store.load(path), Ok(Some(_))))
    }
}
