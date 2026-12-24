use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::graph::{FolderPlan, MovePlan, MoveReport, PlannedEdit, execute, rename_folder};
use voile_core::language::Reason;
use voile_core::watch::same_path;

use super::relocate::{RelocateMessage, relocating};
use crate::browser::search::in_background;
use crate::browser::tab::TabId;
use crate::browser::watching::is_within;
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::common::{Blocked, Common};

#[derive(Debug, Clone, Copy)]
pub(in crate::browser) enum Change {
    Delete,
    Rename,
    Move,
}

impl Change {
    fn blocked_by_unsaved(self, name: String) -> Phrase {
        match self {
            Self::Delete => Blocked::UnsavedBeforeDelete { name },
            Self::Rename => Blocked::UnsavedBeforeRename { name },
            Self::Move => Blocked::UnsavedBeforeMove { name },
        }
        .into()
    }

    fn blocked_by_draft(self, path: &Path) -> Phrase {
        let path = path.display().to_string();
        match self {
            Self::Delete => Blocked::DraftBeforeDelete { path },
            Self::Rename => Blocked::DraftBeforeRename { path },
            Self::Move => Blocked::DraftBeforeMove { path },
        }
        .into()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Relocation {
    Document(Box<MovePlan>),
    Folder(Box<FolderPlan>),
}

pub(super) fn touched(plan: &MovePlan) -> Vec<PathBuf> {
    std::iter::once(plan.from.clone())
        .chain(plan.others.iter().map(|edit| edit.path.clone()))
        .collect()
}

impl Relocation {
    pub(crate) fn from(&self) -> &Path {
        match self {
            Self::Document(plan) => &plan.from,
            Self::Folder(plan) => &plan.from,
        }
    }

    pub(crate) fn to(&self) -> &Path {
        match self {
            Self::Document(plan) => &plan.to,
            Self::Folder(plan) => &plan.to,
        }
    }

    pub(crate) fn unreadable(&self) -> &[(PathBuf, Reason)] {
        match self {
            Self::Document(plan) => &plan.unreadable,
            Self::Folder(plan) => &plan.unreadable,
        }
    }

    pub(crate) fn totals(&self) -> (usize, usize) {
        let edits: Vec<&PlannedEdit> = match self {
            Self::Document(plan) => std::iter::once(&plan.moved).chain(&plan.others).collect(),
            Self::Folder(plan) => plan.edits.iter().collect(),
        };
        let changed = edits.iter().filter(|edit| edit.rewrite.is_changed());
        let links = edits.iter().map(|edit| edit.rewrite.count).sum();
        (changed.count(), links)
    }

    fn library(&self) -> &voile_core::library::LibraryEntry {
        match self {
            Self::Document(plan) => &plan.library,
            Self::Folder(plan) => &plan.library,
        }
    }

    fn destination(&self, path: &Path) -> Option<PathBuf> {
        match self {
            Self::Document(plan) => same_path(path, &plan.from).then(|| plan.to.clone()),
            Self::Folder(plan) => plan.destination(path),
        }
    }

    fn touched(&self) -> Vec<PathBuf> {
        match self {
            Self::Document(plan) => touched(plan),
            Self::Folder(plan) => std::iter::once(plan.from.clone())
                .chain(plan.edits.iter().map(|edit| edit.path.clone()))
                .collect(),
        }
    }
}

impl Browser {
    pub(in crate::browser) fn refuses_to_move(&self, plan: &Relocation) -> Option<Phrase> {
        self.unsaved(&plan.touched(), Change::Move)
    }

    pub(in crate::browser) fn carry_out(
        &mut self,
        plan: Relocation,
    ) -> Result<Task<Message>, Phrase> {
        if let Some(problem) = self.refuses_to_move(&plan) {
            return Err(problem);
        }
        let Some(registry) = self.libraries.registry().cloned() else {
            return Err(Common::NoBackground.into());
        };
        if let Relocation::Folder(plan) = &plan {
            self.resting = Some(plan.from.clone());
        }
        let plan = Arc::new(plan);
        let running = Arc::clone(&plan);
        Ok(Task::perform(
            in_background(move || {
                match running.as_ref() {
                    Relocation::Document(plan) => execute(&registry, plan),
                    Relocation::Folder(plan) => rename_folder(&registry, plan),
                }
                .map_err(Phrase::from)
            }),
            move |report| {
                let report = report.unwrap_or_else(|| Err(Common::NoBackground.into()));
                relocating(RelocateMessage::Done(Arc::clone(&plan), Arc::new(report)))
            },
        ))
    }

    pub(in crate::browser) fn unsaved(&self, paths: &[PathBuf], change: Change) -> Option<Phrase> {
        let concerned = |found: &Path| paths.iter().any(|path| is_within(found, path));
        let mut documents = self.tabs.iter().filter(|tab| tab.is_document());
        if let Some(tab) = documents.find(|tab| tab.is_modified() && concerned(tab.path())) {
            return Some(change.blocked_by_unsaved(tab.title()));
        }
        let store = self.drafts.as_ref()?;
        let loaded = paths
            .iter()
            .find(|path| matches!(store.load(path), Ok(Some(_))))
            .cloned();
        let drafted = loaded.or_else(|| {
            let drafts = store.list().unwrap_or_default();
            drafts
                .into_iter()
                .map(|draft| draft.path)
                .find(|path| concerned(path))
        })?;
        Some(change.blocked_by_draft(&drafted))
    }

    pub(super) fn moved(
        &mut self,
        plan: &Relocation,
        report: &Result<MoveReport, Phrase>,
    ) -> Task<Message> {
        let report = match report {
            Ok(report) => report,
            Err(error) => {
                self.status = Some(Phrase::pending(format!("無法改名／移動：{error}")));
                return self.check_within(plan.from());
            }
        };
        let tabs: Vec<(TabId, PathBuf)> = self
            .tabs
            .iter()
            .filter(|tab| tab.is_document())
            .filter_map(|tab| Some((tab.id, plan.destination(tab.path())?)))
            .collect();
        for (id, to) in tabs {
            self.follow_move(id, &to);
        }
        for (from, to) in self.remembered(plan) {
            self.relocate_histories(&from, &to, false);
        }
        self.sidebar.relocate(|path| plan.destination(path));
        if let Some(tab) = self.active_tab() {
            self.address = tab.address();
        }
        self.status = Some(Phrase::pending(summary(plan, report)));
        let checked = self.check_within(plan.to());
        Task::batch([checked, self.index_changed(plan.library().id())])
    }

    fn remembered(&self, plan: &Relocation) -> Vec<(PathBuf, PathBuf)> {
        let entries = self.tabs.iter().flat_map(|tab| tab.history.entries());
        let pages = entries
            .filter(|entry| !entry.blank)
            .map(|entry| &entry.path);
        let bookmarks = self.bookmarks.list.entries().iter().map(|one| &one.path);
        let visits = self.bookmarks.visits.entries().iter().map(|one| &one.path);
        let noted = self.bookmarks.noted.iter().map(|(_, path)| path);
        let mut found: Vec<(PathBuf, PathBuf)> = pages
            .chain(bookmarks)
            .chain(visits)
            .chain(noted)
            .filter_map(|path| Some((path.clone(), plan.destination(path)?)))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    pub(in crate::browser) fn check_within(&mut self, place: &Path) -> Task<Message> {
        let mut paths: Vec<PathBuf> = self
            .tabs
            .iter()
            .filter(|tab| tab.is_document() && is_within(tab.path(), place))
            .map(|tab| tab.path().to_path_buf())
            .collect();
        paths.sort();
        paths.dedup();
        Task::batch(
            paths
                .iter()
                .map(|path| self.check(path, 0))
                .collect::<Vec<_>>(),
        )
    }
}

fn summary(plan: &Relocation, report: &MoveReport) -> String {
    let to = plan.to();
    let name = plan
        .library()
        .relative(to)
        .unwrap_or_else(|| to.display().to_string());
    let links: usize = report.updated.iter().map(|(_, count)| count).sum();
    let done = match plan {
        Relocation::Document(_) => format!("已移到 {name}"),
        Relocation::Folder(_) => format!("資料夾已改名為 {name}"),
    };
    let mut message = format!(
        "{done}，更新了 {} 份文件中的 {links} 個連結",
        report.updated.len()
    );
    if !report.skipped.is_empty() {
        let skipped: Vec<String> = report
            .skipped
            .iter()
            .map(|(path, _)| path.display().to_string())
            .collect();
        let _ = write!(
            message,
            "；{} 份文件在移動途中被其他程式修改，沒有更新：{}",
            skipped.len(),
            skipped.join("、")
        );
    }
    if let Some(problem) = &report.index_problem {
        let _ = write!(message, "；書庫索引稍後才會更新（{problem}）");
    }
    message
}
