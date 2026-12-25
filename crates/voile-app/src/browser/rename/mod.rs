mod view;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use iced::widget::{Id, operation};
use voile_core::create::{renamed_document, renamed_folder};
use voile_core::graph::{MoveReport, plan_move, plan_rename_folder};

use super::dialog::Dialog;
use super::links::{Change, Relocation};
use super::search::in_background;
use super::sidebar::chosen::TreeItem;
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::common::{Blocked, Common};
use crate::i18n::rename::Problem;
pub(super) use view::{problem_text, rename_view};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RenameMessage {
    Ask(TreeItem),
    Name(String),
    Submit,
    Planned(PathBuf, Arc<Result<Relocation, Phrase>>),
    Confirm,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stage {
    Naming,
    Planning(PathBuf),
    Confirming(Arc<Relocation>),
    Running,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RenameForm {
    pub(crate) item: TreeItem,
    pub(crate) name: String,
    pub(crate) problem: Option<Phrase>,
    pub(crate) stage: Stage,
}

impl RenameForm {
    fn target(&self) -> Result<PathBuf, Phrase> {
        let target = match &self.item {
            TreeItem::Document(path) => renamed_document(path, &self.name),
            TreeItem::Folder(path) => renamed_folder(path, &self.name),
        }
        .map_err(Phrase::from)?;
        if target == self.item.path() {
            return Err(Problem::SameName.into());
        }
        Ok(target)
    }

    fn fail(&mut self, problem: Phrase) {
        self.problem = Some(problem);
        self.stage = Stage::Naming;
    }
}

pub(super) fn input_id() -> Id {
    Id::new("rename-name")
}

fn stem_length(item: &TreeItem, name: &str) -> usize {
    let stem = match item {
        TreeItem::Document(_) => Path::new(name).file_stem(),
        TreeItem::Folder(_) => None,
    };
    stem.map_or(name, |stem| stem.to_str().unwrap_or(name))
        .chars()
        .count()
}

impl Browser {
    pub(super) fn renaming(&mut self, message: RenameMessage) -> Task<Message> {
        match message {
            RenameMessage::Ask(item) => self.ask_new_name(item),
            RenameMessage::Name(name) => {
                if let Some(form) = self.rename_form()
                    && form.stage != Stage::Running
                {
                    form.name = name;
                    form.problem = None;
                    form.stage = Stage::Naming;
                }
                Task::none()
            }
            RenameMessage::Submit => self.submit_new_name(),
            RenameMessage::Planned(to, plan) => self.new_name_planned(&to, &plan),
            RenameMessage::Confirm => match self.rename_form().map(|form| form.stage.clone()) {
                Some(Stage::Confirming(plan)) => self.rename(Relocation::clone(&plan)),
                _ => Task::none(),
            },
        }
    }

    fn rename_form(&mut self) -> Option<&mut RenameForm> {
        match &mut self.dialog {
            Some(Dialog::Rename(form)) => Some(form),
            _ => None,
        }
    }

    fn ask_new_name(&mut self, item: TreeItem) -> Task<Message> {
        if self.dialog.is_some() {
            return Task::none();
        }
        self.close_menus();
        if let Some(problem) =
            self.refuses_change(&item, Change::Rename, Blocked::PromptBeforeRename)
        {
            self.status = Some(problem);
            return Task::none();
        }
        let name = item.name();
        let selected = stem_length(&item, &name);
        self.sidebar.unchoose();
        self.show_dialog(Dialog::Rename(RenameForm {
            item,
            name,
            problem: None,
            stage: Stage::Naming,
        }))
        .chain(operation::focus(input_id()))
        .chain(operation::select_range(input_id(), 0, selected))
    }

    fn submit_new_name(&mut self) -> Task<Message> {
        let registry = self.libraries.registry().cloned();
        let Some(form) = self
            .rename_form()
            .filter(|form| form.stage == Stage::Naming)
        else {
            return Task::none();
        };
        let target = form.target();
        let (to, registry) = match (target, registry) {
            (Ok(to), Some(registry)) => (to, registry),
            (Err(problem), _) => {
                form.fail(problem);
                return operation::focus(input_id());
            }
            (_, None) => {
                form.fail(Problem::NoLibraries.into());
                return Task::none();
            }
        };
        form.stage = Stage::Planning(to.clone());
        let item = form.item.clone();
        let place = to.clone();
        Task::perform(
            in_background(move || {
                match &item {
                    TreeItem::Document(from) => plan_move(&registry, from, &place)
                        .map(|plan| Relocation::Document(Box::new(plan))),
                    TreeItem::Folder(from) => plan_rename_folder(&registry, from, &place)
                        .map(|plan| Relocation::Folder(Box::new(plan))),
                }
                .map_err(Phrase::from)
            }),
            move |plan| {
                let plan = plan.unwrap_or_else(|| Err(Common::NoBackground.into()));
                Message::Rename(RenameMessage::Planned(to.clone(), Arc::new(plan)))
            },
        )
    }

    fn new_name_planned(&mut self, to: &Path, plan: &Result<Relocation, Phrase>) -> Task<Message> {
        let checked = plan.clone().and_then(|plan| {
            let problem = self.refuses_to_move(&plan);
            problem.map_or(Ok(plan), Err)
        });
        let Some(form) = self
            .rename_form()
            .filter(|form| matches!(&form.stage, Stage::Planning(awaited) if awaited == to))
        else {
            return Task::none();
        };
        match checked {
            Err(problem) => {
                form.fail(problem);
                Task::none()
            }
            Ok(plan) if plan.totals().0 == 0 && plan.unreadable().is_empty() => self.rename(plan),
            Ok(plan) => {
                form.stage = Stage::Confirming(Arc::new(plan));
                Task::none()
            }
        }
    }

    fn rename(&mut self, plan: Relocation) -> Task<Message> {
        let started = self.carry_out(plan);
        let Some(form) = self.rename_form() else {
            return started.unwrap_or_else(|_| Task::none());
        };
        match started {
            Ok(task) => {
                form.stage = Stage::Running;
                task
            }
            Err(problem) => {
                form.fail(problem);
                Task::none()
            }
        }
    }

    pub(super) fn renamed(&mut self, plan: &Relocation, report: &Result<MoveReport, Phrase>) {
        let Some(form) = self
            .rename_form()
            .filter(|form| form.stage == Stage::Running && form.item.path() == plan.from())
        else {
            return;
        };
        match report {
            Ok(_) => self.dialog = None,
            Err(error) => {
                let error = error.clone();
                form.fail(Problem::Failed { error }.into());
            }
        }
    }
}
