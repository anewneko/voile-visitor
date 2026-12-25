use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::draft::ContentHash;
use voile_core::graph::{MovePlan, MoveReport, plan_move};
use voile_core::watch::same_path;

use super::moving::{Change, Relocation, touched};
use super::{LinkMessage, links};
use crate::browser::search::in_background;
use crate::browser::tab::TabId;
use crate::browser::watching::refresh;
use crate::browser::{Browser, Message};
use crate::conflict::Prompt;
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::links::Moving;

const MARKDOWN: [&str; 2] = ["md", "markdown"];

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RelocateMessage {
    Start,
    Chosen {
        tab: TabId,
        from: PathBuf,
        to: Option<PathBuf>,
    },
    Planned(TabId, Arc<Result<MovePlan, Phrase>>),
    Done(Arc<Relocation>, Arc<Result<MoveReport, Phrase>>),
}

pub(super) fn relocating(message: RelocateMessage) -> Message {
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
                    Err(error) => {
                        let error = error.clone();
                        self.status = Some(Moving::Failed { error }.into());
                    }
                }
                Task::none()
            }
            RelocateMessage::Done(plan, report) => {
                self.resting = None;
                let task = self.moved(&plan, &report);
                self.renamed(&plan, &report);
                task
            }
        }
    }

    pub(in crate::browser) fn can_move(&self) -> bool {
        self.movable().is_ok()
    }

    fn movable(&self) -> Result<(TabId, PathBuf), Moving> {
        let tab = self.active_document().ok_or(Moving::NoDocument)?;
        let loaded = tab.content.loaded().ok_or(Moving::NotLoaded)?;
        if loaded.prompt.is_some() {
            return Err(Moving::PromptOpen);
        }
        let registry = self.libraries.registry().ok_or(Moving::NotInLibrary)?;
        registry
            .library_of(tab.path())
            .ok_or(Moving::NotInLibrary)?;
        Ok((tab.id, tab.path().to_path_buf()))
    }

    fn start_move(&mut self) -> Task<Message> {
        let (tab, from) = match self.movable() {
            Ok(found) => found,
            Err(reason) => {
                self.status = Some(reason.into());
                return Task::none();
            }
        };
        if let Some(problem) = self.unsaved(std::slice::from_ref(&from), Change::Move) {
            self.status = Some(problem);
            return Task::none();
        }
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(Moving::Picker.to_string())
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
            in_background(move || plan_move(&registry, &from, &to).map_err(Phrase::from)),
            move |plan| {
                let plan = plan.unwrap_or_else(|| Err(Common::NoBackground.into()));
                relocating(RelocateMessage::Planned(tab, Arc::new(plan)))
            },
        )
    }

    fn ask_to_move(&mut self, id: TabId, plan: &MovePlan) {
        if let Some(problem) = self.unsaved(&touched(plan), Change::Move) {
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
        match self.carry_out(Relocation::Document(Box::new(plan))) {
            Ok(task) => task,
            Err(problem) => {
                self.status = Some(problem);
                Task::none()
            }
        }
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
