use std::path::{Path, PathBuf};

use voile_core::batch::{SkipReason, Skipped};
use voile_core::graph::{RepairEdit, RepairPlan, RepairReport};
use voile_core::watch::same_path;

use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::repair as words;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) edit: RepairEdit,
    pub(crate) include: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Review {
    pub(crate) plan: RepairPlan,
    pub(crate) rows: Vec<Row>,
    pub(crate) held: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Outcome {
    pub(super) plan: RepairPlan,
    pub(super) report: RepairReport,
    pub(super) left: Vec<(PathBuf, Phrase)>,
}

impl Review {
    pub(super) fn new(
        mut plan: RepairPlan,
        page: Option<PathBuf>,
        holds: impl Fn(&Path) -> bool,
    ) -> Self {
        let (kept, free): (Vec<RepairEdit>, Vec<RepairEdit>) = plan
            .edits
            .drain(..)
            .partition(|edit| holds(&edit.edit.path));
        let mut held: Vec<PathBuf> = kept.into_iter().map(|edit| edit.edit.path).collect();
        if let Some(page) = page.filter(|page| holds(page))
            && !held.iter().any(|path| same_path(path, &page))
        {
            held.push(page);
        }
        let row = |edit| Row {
            edit,
            include: true,
        };
        Self {
            rows: free.into_iter().map(row).collect(),
            plan,
            held,
        }
    }

    pub(super) fn include(&mut self, index: usize, include: bool) {
        if let Some(row) = self.rows.get_mut(index) {
            row.include = include;
        }
    }

    pub(super) fn totals(&self) -> (usize, usize, usize) {
        let chosen = self.rows.iter().filter(|row| row.include);
        chosen.fold((0, 0, 0), |(documents, links, lost), row| {
            let count = row.edit.edit.rewrite.count;
            (documents + 1, links + count, lost + row.edit.lost)
        })
    }

    pub(super) fn split(
        self,
        holds: impl Fn(&Path) -> bool,
    ) -> (RepairPlan, Vec<(PathBuf, Phrase)>) {
        let mut plan = self.plan;
        let mut left = Vec::new();
        for Row { edit, include } in self.rows {
            if !include {
                left.push((edit.edit.path, words::Outcome::Unchecked.into()));
            } else if holds(&edit.edit.path) {
                left.push((edit.edit.path, SkipReason::Unsaved.into()));
            } else {
                plan.edits.push(edit);
            }
        }
        let held = self.held.into_iter();
        left.extend(held.map(|path| (path, SkipReason::Unsaved.into())));
        (plan, left)
    }

    pub(crate) fn warnings(&self) -> Vec<Phrase> {
        let held = self
            .held
            .iter()
            .map(|path| note(&self.plan, path, SkipReason::Unsaved.into()));
        held.chain(remaining(&self.plan)).collect()
    }
}

impl Outcome {
    pub(super) fn summary(&self) -> words::Outcome {
        let links: usize = self.report.updated.iter().map(|(_, count)| count).sum();
        let documents = self.report.updated.len();
        let skipped = self.left.len() + self.report.skipped.len();
        if skipped > 0 {
            words::Outcome::PartlyRepaired {
                documents,
                links,
                skipped,
            }
        } else {
            words::Outcome::Repaired { documents, links }
        }
    }

    pub(super) fn notes(&self) -> Vec<Phrase> {
        let skipped = self
            .report
            .skipped
            .iter()
            .map(|Skipped { path, reason }| note(&self.plan, path, reason.clone().into()));
        let left = self
            .left
            .iter()
            .map(|(path, reason)| note(&self.plan, path, reason.clone()));
        let mut notes: Vec<Phrase> = skipped.chain(left).chain(remaining(&self.plan)).collect();
        if let Some(problem) = &self.report.index_problem {
            let error = problem.clone().into();
            notes.push(Common::IndexLaterNote { error }.into());
        }
        notes
    }
}

fn remaining(plan: &RepairPlan) -> impl Iterator<Item = Phrase> {
    let unwritable = plan.unwritable.iter().map(|(path, count)| {
        let count = *count;
        note(plan, path, words::Outcome::Unwritable { count }.into())
    });
    let unreadable = plan
        .unreadable
        .iter()
        .map(|(path, reason)| note(plan, path, reason.clone().into()));
    unwritable.chain(unreadable)
}

fn note(plan: &RepairPlan, path: &Path, reason: Phrase) -> Phrase {
    let name = plan
        .library
        .relative(path)
        .unwrap_or_else(|| path.display().to_string());
    Common::Because { name, reason }.into()
}
