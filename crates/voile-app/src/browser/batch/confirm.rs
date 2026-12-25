use std::path::{Path, PathBuf};

use voile_core::batch::TagChange;
use voile_core::draft::ContentHash;
use voile_core::watch::same_path;

use super::Action;
use crate::browser::Browser;
use crate::i18n::List;
use crate::i18n::batch::Confirm;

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

    pub(crate) fn question(&self) -> Confirm {
        let count = self.paths.len();
        match &self.work {
            Work::Tags(TagChange::Add(tags)) => {
                let tags = List(tags.clone());
                Confirm::AddTags { count, tags }
            }
            Work::Tags(TagChange::Remove(tags)) => {
                let tags = List(tags.clone());
                Confirm::RemoveTags { count, tags }
            }
            Work::Tags(TagChange::Archive) => Confirm::Archive { count },
            Work::Tags(TagChange::Unarchive) => Confirm::Unarchive { count },
            Work::Replace {
                find,
                with,
                occurrences,
                ..
            } => Confirm::Replace {
                count,
                find: find.clone(),
                with: with.clone(),
                occurrences: *occurrences,
            },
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
        self.search_page_mut().batch.pending = Some(pending);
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
