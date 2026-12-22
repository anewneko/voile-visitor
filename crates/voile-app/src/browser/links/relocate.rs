use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::draft::ContentHash;
use voile_core::graph::{MovePlan, MoveReport, execute, plan_move};
use voile_core::watch::same_path;

use super::{LinkMessage, links};
use crate::browser::search::in_background;
use crate::browser::tab::TabId;
use crate::browser::watching::refresh;
use crate::browser::{Browser, Message};
use crate::conflict::Prompt;

const NO_DOCUMENT: &str = "沒有開啟的文件可以改名或移動";
const NOT_LOADED: &str = "這一頁沒有載入文件，無法改名或移動";
const PROMPT_OPEN: &str = "請先處理分頁上的詢問卡片，再改名或移動";
const NOT_IN_LIBRARY: &str = "只有書庫內的文件可以改名或移動（在「⋯」選單的「書庫」登錄資料夾）";
const NO_WORKER: &str = "無法啟動背景工作";
const MARKDOWN: [&str; 2] = ["md", "markdown"];

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RelocateMessage {
    Start,
    Chosen {
        tab: TabId,
        from: PathBuf,
        to: Option<PathBuf>,
    },
    Planned(TabId, Arc<Result<MovePlan, String>>),
    Done(Arc<MovePlan>, Arc<Result<MoveReport, String>>),
}

fn relocating(message: RelocateMessage) -> Message {
    links(LinkMessage::Relocate(message))
}

impl Browser {
    pub(super) fn moving(&mut self, message: RelocateMessage) -> Task<Message> {
        match message {
            RelocateMessage::Start => self.start_move(),
            RelocateMessage::Chosen { to: None, .. } => Task::none(),
            RelocateMessage::Chosen {
                tab,
                from,
                to: Some(to),
            } => self.plan(tab, from, to),
            RelocateMessage::Planned(tab, plan) => {
                match plan.as_ref() {
                    Ok(plan) => self.ask_to_move(tab, plan),
                    Err(error) => self.status = Some(format!("無法改名／移動：{error}")),
                }
                Task::none()
            }
            RelocateMessage::Done(plan, report) => {
                self.moved(&plan, &report);
                Task::none()
            }
        }
    }

    pub(in crate::browser) fn can_move(&self) -> bool {
        self.movable().is_ok()
    }

    fn movable(&self) -> Result<(TabId, PathBuf), &'static str> {
        let tab = self.active_document().ok_or(NO_DOCUMENT)?;
        let loaded = tab.content.loaded().ok_or(NOT_LOADED)?;
        if loaded.prompt.is_some() {
            return Err(PROMPT_OPEN);
        }
        let registry = self.libraries.registry().ok_or(NOT_IN_LIBRARY)?;
        registry.library_of(tab.path()).ok_or(NOT_IN_LIBRARY)?;
        Ok((tab.id, tab.path().to_path_buf()))
    }

    fn start_move(&mut self) -> Task<Message> {
        let (tab, from) = match self.movable() {
            Ok(found) => found,
            Err(reason) => {
                self.status = Some(reason.to_owned());
                return Task::none();
            }
        };
        if let Some(problem) = self.unsaved(std::slice::from_ref(&from)) {
            self.status = Some(problem);
            return Task::none();
        }
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("改名／移動到…（只能在同一個書庫內）")
            .add_filter("Markdown", &MARKDOWN);
        if let Some(folder) = from.parent() {
            dialog = dialog.set_directory(folder);
        }
        if let Some(name) = from.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        Task::perform(
            async move {
                dialog
                    .save_file()
                    .await
                    .map(|file| file.path().to_path_buf())
            },
            move |to| {
                relocating(RelocateMessage::Chosen {
                    tab,
                    from: from.clone(),
                    to,
                })
            },
        )
    }

    fn plan(&mut self, tab: TabId, from: PathBuf, to: PathBuf) -> Task<Message> {
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        Task::perform(
            in_background(move || plan_move(&registry, &from, &to).map_err(|e| e.to_string())),
            move |plan| {
                let plan = plan.unwrap_or_else(|| Err(NO_WORKER.to_owned()));
                relocating(RelocateMessage::Planned(tab, Arc::new(plan)))
            },
        )
    }

    fn ask_to_move(&mut self, id: TabId, plan: &MovePlan) {
        let paths: Vec<PathBuf> = std::iter::once(plan.from.clone())
            .chain(plan.others.iter().map(|edit| edit.path.clone()))
            .collect();
        if let Some(problem) = self.unsaved(&paths) {
            self.status = Some(problem);
            return;
        }
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if !same_path(tab.path(), &plan.from) {
            return;
        }
        if let Some(loaded) = tab.content.loaded_mut()
            && loaded.prompt.is_none()
        {
            loaded.prompt = Some(Prompt::Move(Box::new(plan.clone())));
        }
    }

    pub(in crate::browser) fn confirm_move(&mut self, plan: MovePlan) -> Task<Message> {
        let paths: Vec<PathBuf> = std::iter::once(plan.from.clone())
            .chain(plan.others.iter().map(|edit| edit.path.clone()))
            .collect();
        if let Some(problem) = self.unsaved(&paths) {
            self.status = Some(problem);
            return Task::none();
        }
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        let plan = Arc::new(plan);
        let running = Arc::clone(&plan);
        Task::perform(
            in_background(move || execute(&registry, &running).map_err(|e| e.to_string())),
            move |report| {
                let report = report.unwrap_or_else(|| Err(NO_WORKER.to_owned()));
                relocating(RelocateMessage::Done(Arc::clone(&plan), Arc::new(report)))
            },
        )
    }

    fn unsaved(&self, paths: &[PathBuf]) -> Option<String> {
        for path in paths {
            let modified = self
                .tabs
                .iter()
                .find(|tab| tab.is_document() && same_path(tab.path(), path) && tab.is_modified());
            if let Some(tab) = modified {
                return Some(format!(
                    "「{}」有未存的變更，請先存檔或捨棄後再改名／移動",
                    tab.title()
                ));
            }
            let drafted = self
                .drafts
                .as_ref()
                .is_some_and(|store| matches!(store.load(path), Ok(Some(_))));
            if drafted {
                return Some(format!(
                    "{} 有未存的草稿，請先開啟並存檔或捨棄後再改名／移動",
                    path.display()
                ));
            }
        }
        None
    }

    fn moved(&mut self, plan: &MovePlan, report: &Result<MoveReport, String>) {
        let report = match report {
            Ok(report) => report,
            Err(error) => {
                self.status = Some(format!("無法改名／移動：{error}"));
                return;
            }
        };
        let ids: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|tab| tab.is_document() && same_path(tab.path(), &plan.from))
            .map(|tab| tab.id)
            .collect();
        for id in ids {
            self.follow_move(id, &plan.to);
        }
        self.relocate_histories(&plan.from, &plan.to, false);
        if let Some(tab) = self.active_tab() {
            self.address = tab.address();
        }
        self.status = Some(summary(plan, report));
    }

    pub(super) fn follow_move(&mut self, id: TabId, to: &Path) {
        let theme = self.theme();
        let serial = self.new_serial();
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        tab.history.current_mut().path = to.to_path_buf();
        match tab.content.loaded_mut() {
            Some(loaded) if !loaded.editor.is_modified() => {
                if let Ok(text) = fs::read_to_string(to)
                    && ContentHash::of(&text) != loaded.base
                {
                    refresh(loaded, text);
                }
            }
            Some(_) => {}
            None => {
                tab.reload(&theme, serial);
                self.recover(id);
            }
        }
    }
}

fn summary(plan: &MovePlan, report: &MoveReport) -> String {
    let name = plan
        .library
        .relative(&plan.to)
        .unwrap_or_else(|| plan.to.display().to_string());
    let links: usize = report.updated.iter().map(|(_, count)| count).sum();
    let mut message = format!(
        "已移到 {name}，更新了 {} 份文件中的 {links} 個連結",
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
