use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::batch::{BatchReport, SkipReason, apply_replace, apply_tags};
use voile_core::draft::ContentHash;
use voile_core::watch::same_path;

use super::confirm::Work;
use super::{Action, BatchMessage, Outcome, Panel, batch};
use crate::browser::search::in_background;
use crate::browser::watching::refresh;
use crate::browser::{Browser, Message};
use crate::i18n::batch::{self as words, Count};
use crate::i18n::common::Common;
use crate::i18n::{List, Phrase};

impl Action {
    fn finished(self, counts: Vec<Count>) -> words::Outcome {
        let counts = List(counts);
        match self {
            Self::AddTags => words::Outcome::AddedTags { counts },
            Self::RemoveTags => words::Outcome::RemovedTags { counts },
            Self::Archive => words::Outcome::Archived { counts },
            Self::Unarchive => words::Outcome::Unarchived { counts },
            Self::Replace => words::Outcome::Replaced { counts },
        }
    }

    fn failed(self, error: Phrase) -> words::Outcome {
        match self {
            Self::AddTags => words::Outcome::CannotAddTags { error },
            Self::RemoveTags => words::Outcome::CannotRemoveTags { error },
            Self::Archive => words::Outcome::CannotArchive { error },
            Self::Unarchive => words::Outcome::CannotUnarchive { error },
            Self::Replace => words::Outcome::CannotReplace { error },
        }
    }
}

impl Browser {
    pub(super) fn run_batch(&mut self) -> Task<Message> {
        let page = self.search_page_mut();
        if page.batch.running {
            return Task::none();
        }
        let Some(pending) = page.batch.pending.take() else {
            return Task::none();
        };
        let (held, free): (Vec<PathBuf>, Vec<PathBuf>) = pending
            .paths
            .into_iter()
            .partition(|path| self.holds_changes(path));
        let page = self.search_page_mut();
        page.batch.running = true;
        page.batch.outcome = None;
        let action = pending.action;
        let work = pending.work;
        Task::perform(
            in_background(move || {
                let mut report = execute(&work, &free)?;
                for path in held {
                    report.skip(path, SkipReason::Unsaved);
                }
                Ok(report)
            }),
            move |report| {
                let report = report.unwrap_or_else(|| Err(Common::NoBackground.into()));
                batch(BatchMessage::Done(action, Arc::new(report)))
            },
        )
    }

    pub(super) fn batch_done(&mut self, action: Action, report: &Result<BatchReport, Phrase>) {
        self.search_page_mut().batch.running = false;
        let report = match report {
            Ok(report) => report,
            Err(error) => {
                self.status = Some(action.failed(error.clone()).into());
                return;
            }
        };
        for path in &report.changed {
            self.refresh_open(path);
        }
        self.status = Some(summary(action, report).into());
        let page = self.search_page_mut();
        page.batch.panel = Panel::Closed;
        page.batch.outcome = Some(Outcome {
            action,
            report: report.clone(),
        });
    }

    fn refresh_open(&mut self, path: &PathBuf) {
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        let hash = ContentHash::of(&text);
        for tab in &mut self.tabs {
            if !tab.is_document() || !same_path(tab.path(), path) {
                continue;
            }
            if let Some(loaded) = tab.content.loaded_mut()
                && !loaded.editor.is_modified()
                && loaded.prompt.is_none()
                && loaded.base != hash
            {
                refresh(loaded, text.clone());
            }
        }
    }
}

fn execute(work: &Work, paths: &[PathBuf]) -> Result<BatchReport, Phrase> {
    match work {
        Work::Tags(change) => apply_tags(paths, change).map_err(Phrase::from),
        Work::Replace {
            find,
            with,
            targets,
            ..
        } => {
            let targets: Vec<_> = targets
                .iter()
                .filter(|(path, _)| paths.iter().any(|free| same_path(free, path)))
                .cloned()
                .collect();
            apply_replace(&targets, find, with).map_err(Phrase::from)
        }
    }
}

pub(crate) fn summary(action: Action, report: &BatchReport) -> words::Outcome {
    let documents = report.changed.len();
    let occurrences = report.occurrences;
    let changed = if action == Action::Replace && occurrences > 0 {
        Count::Replaced {
            documents,
            occurrences,
        }
    } else {
        Count::Changed { documents }
    };
    let mut counts = vec![changed];
    if !report.unchanged.is_empty() {
        let documents = report.unchanged.len();
        counts.push(Count::Unchanged { documents });
    }
    if !report.skipped.is_empty() {
        let documents = report.skipped.len();
        counts.push(Count::Skipped { documents });
    }
    action.finished(counts)
}
