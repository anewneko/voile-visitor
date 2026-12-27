use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::delete::RecycleError;
use voile_core::draft::ContentHash;
use voile_core::organize::{AnchorMap, Operation, OrganizeReport, Reorganization, execute};
use voile_core::watch::same_path;

use super::confirm::involved;
use super::form::Step;
use super::{OrganizeMessage, organizing};
use crate::browser::search::in_background;
use crate::browser::tab::TabId;
use crate::browser::watching::refresh;
use crate::browser::{Browser, Message};
use crate::i18n::common::Common;
use crate::i18n::organize::Refusal;
use crate::i18n::organize_plan::Outcome;
use crate::i18n::{Clauses, Phrase};

impl Browser {
    pub(super) fn held(&self, paths: &[PathBuf]) -> Option<Phrase> {
        let path = paths.iter().find(|path| self.holds_changes(path))?;
        let path = path.display().to_string();
        Some(Refusal::Held { path }.into())
    }

    pub(super) fn run_organize(&mut self) -> Task<Message> {
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        let Some(Step::Confirm(plan)) = self.organize_form().map(|organize| organize.step.clone())
        else {
            return Task::none();
        };
        if let Some(problem) = self.held(&involved(&plan)) {
            self.set_step(Step::Failed(problem));
            return Task::none();
        }
        self.set_step(Step::Running);
        let running = Arc::clone(&plan);
        let bin = self.recycle;
        Task::perform(
            in_background(move || execute(&registry, &running, bin).map_err(Phrase::from)),
            move |report| {
                let report = report.unwrap_or_else(|| Err(Common::NoBackground.into()));
                organizing(OrganizeMessage::Done(Arc::clone(&plan), Arc::new(report)))
            },
        )
    }

    pub(super) fn organized(
        &mut self,
        plan: &Reorganization,
        report: &Result<OrganizeReport, Phrase>,
    ) -> Task<Message> {
        let report = match report {
            Ok(report) => report,
            Err(error) => {
                self.set_step(Step::Failed(error.clone()));
                return Task::none();
            }
        };
        let initiator = self.organize_form().and_then(|organize| organize.tab);
        let written: Vec<PathBuf> = report
            .written
            .iter()
            .chain(&report.updated)
            .map(|(path, _)| path.clone())
            .collect();
        self.refresh_written(&written);
        self.search_page_mut().batch.forget(&report.deleted);
        let tasks = self.follow_map(&plan.map, &report.deleted, initiator);
        if let Some(tab) = self.active_tab() {
            self.address = tab.address();
        }
        self.status = Some(summary(plan, report).into());
        let problems = problems(report);
        if problems.is_empty() {
            self.dialog = None;
        } else {
            self.set_step(Step::Finished(problems));
        }
        Task::batch(tasks)
    }

    pub(in crate::browser) fn refresh_written(&mut self, written: &[PathBuf]) {
        for tab in self.tabs.iter_mut().filter(|tab| tab.is_document()) {
            if !written.iter().any(|path| same_path(path, tab.path())) {
                continue;
            }
            let path = tab.path().to_path_buf();
            if let Some(loaded) = tab.content.loaded_mut()
                && !loaded.editor.is_modified()
                && let Ok(text) = fs::read_to_string(&path)
                && ContentHash::of(&text) != loaded.base
            {
                refresh(loaded, text);
            }
        }
    }

    fn follow_map(
        &mut self,
        map: &AnchorMap,
        deleted: &[PathBuf],
        initiator: Option<TabId>,
    ) -> Vec<Task<Message>> {
        let remap = |path: &Path, anchor: Option<&str>| {
            map.moved(path, anchor)
                .map(|destination| (destination.path, destination.anchor))
        };
        let mut moved: Vec<TabId> = Vec::new();
        for tab in &mut self.tabs {
            let before = tab.path().to_path_buf();
            let stays =
                initiator == Some(tab.id) && !deleted.iter().any(|path| same_path(path, &before));
            if let Some(loading) = &mut tab.loading {
                loading.history.remap(remap);
                loading.stale = true;
            }
            if stays {
                tab.history.remap_staying(remap);
            } else {
                tab.history.remap(remap);
            }
            if !same_path(tab.path(), &before) {
                moved.push(tab.id);
            }
        }
        if self.bookmarks.list.remap(remap) {
            self.save_bookmarks();
        }
        for (from, destination) in map.replaced() {
            if deleted.iter().any(|path| same_path(path, from)) {
                self.relocate_bookmarks(from, &destination.path);
            }
        }
        moved.into_iter().map(|id| self.reload_tab(id)).collect()
    }
}

fn summary(plan: &Reorganization, report: &OrganizeReport) -> Clauses {
    let (links, documents) = plan.link_totals();
    let done = match plan.operation {
        Operation::Move { blocks } => Outcome::Moved {
            blocks,
            documents,
            links,
        },
        Operation::Split { sections } => Outcome::Split {
            sections,
            documents,
            links,
        },
        Operation::Merge { documents: merged } => Outcome::Merged {
            merged,
            documents,
            links,
        },
    };
    let recycled = report.deleted.len() - report.destroyed.len();
    let kept = report.kept.len();
    let destroyed = report.destroyed.len();
    let skipped = report.skipped.len();
    let rest = [
        (recycled, Outcome::Recycled { count: recycled }),
        (kept, Outcome::Kept { count: kept }),
        (destroyed, Outcome::Destroyed { count: destroyed }),
        (skipped, Outcome::Skipped { count: skipped }),
    ];
    let rest = rest.into_iter().filter(|(count, _)| *count > 0);
    let clauses = std::iter::once(done).chain(rest.map(|(_, clause)| clause));
    Clauses(clauses.map(Phrase::from).collect())
}

fn problems(report: &OrganizeReport) -> Vec<Phrase> {
    let shown = |path: &Path| path.display().to_string();
    let kept = report
        .kept
        .iter()
        .map(|(path, reason)| Outcome::KeptBecause {
            path: shown(path),
            reason: reason.clone().into(),
        })
        .map(Phrase::from);
    let destroyed = report
        .destroyed
        .iter()
        .map(|path| Common::Because {
            name: shown(path),
            reason: RecycleError::Destroyed.into(),
        })
        .map(Phrase::from);
    let skipped = report
        .skipped
        .iter()
        .map(|(path, reason)| Outcome::SkippedBecause {
            path: shown(path),
            reason: reason.clone().into(),
        })
        .map(Phrase::from);
    let mut lines: Vec<Phrase> = kept.chain(destroyed).chain(skipped).collect();
    if let Some(problem) = &report.index_problem {
        let error = problem.clone().into();
        lines.push(Common::IndexLaterNote { error }.into());
    }
    lines
}
