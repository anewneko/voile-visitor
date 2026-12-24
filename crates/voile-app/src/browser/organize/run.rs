use std::fmt::Write as _;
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
use crate::i18n::Phrase;

const NO_WORKER: &str = "無法啟動背景工作";

impl Browser {
    pub(super) fn held(&self, paths: &[PathBuf]) -> Option<String> {
        let path = paths.iter().find(|path| self.holds_changes(path))?;
        Some(format!(
            "{} 有未存的變更或草稿，請先儲存或捨棄後再操作",
            path.display()
        ))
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
            in_background(move || execute(&registry, &running, bin).map_err(|e| e.to_string())),
            move |report| {
                let report = report.unwrap_or_else(|| Err(NO_WORKER.to_owned()));
                organizing(OrganizeMessage::Done(Arc::clone(&plan), Arc::new(report)))
            },
        )
    }

    pub(super) fn organized(
        &mut self,
        plan: &Reorganization,
        report: &Result<OrganizeReport, String>,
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
        self.status = Some(Phrase::pending(summary(plan, report)));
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

fn summary(plan: &Reorganization, report: &OrganizeReport) -> String {
    let (links, documents) = plan.link_totals();
    let done = match plan.operation {
        Operation::Move { blocks } => format!("已搬移 {blocks} 個段落"),
        Operation::Split { sections } => format!("已拆成 {sections} 份新文件"),
        Operation::Merge { documents } => format!("已把 {documents} 份文件合成一份"),
    };
    let mut message = format!("{done}，更新了 {documents} 份文件中的 {links} 個連結");
    let recycled = report.deleted.len() - report.destroyed.len();
    for (count, what) in [
        (recycled, "原檔已移到資源回收筒"),
        (report.kept.len(), "原檔還在原處"),
        (report.destroyed.len(), "原檔已直接刪除"),
        (report.skipped.len(), "文件沒有更新"),
    ] {
        if count > 0 {
            let _ = write!(message, "；{count} 份{what}");
        }
    }
    message
}

fn problems(report: &OrganizeReport) -> Vec<String> {
    let kept = report
        .kept
        .iter()
        .map(|(path, reason)| format!("原檔還在 {}：{reason}", path.display()));
    let destroyed = report
        .destroyed
        .iter()
        .map(|path| format!("{}：{}", path.display(), RecycleError::Destroyed));
    let skipped = report
        .skipped
        .iter()
        .map(|(path, reason)| format!("沒有更新 {}：{reason}", path.display()));
    let mut lines: Vec<String> = kept.chain(destroyed).chain(skipped).collect();
    if let Some(problem) = &report.index_problem {
        lines.push(format!("書庫索引稍後才會更新：{problem}"));
    }
    lines
}
