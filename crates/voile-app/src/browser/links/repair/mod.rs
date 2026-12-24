mod confirm;
mod review;
mod view;

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::graph::{
    BrokenTarget, Created, RepairOptions, RepairPlan, create_missing, plan_repair, repair,
    repair_options,
};
use voile_core::library::Registry;

use super::relocate::NO_WORKER;
use super::{LinkMessage, links};
use crate::browser::dialog::Dialog;
use crate::browser::search::in_background;
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
pub(crate) use review::{Outcome, Review};
pub(in crate::browser) use view::repair_view;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RepairMessage {
    Open {
        target: BrokenTarget,
        from_list: bool,
    },
    Listed(u64, Arc<Result<RepairOptions, String>>),
    Pick(usize),
    Planned(u64, Arc<Result<RepairPlan, String>>),
    Include(usize, bool),
    Back,
    Run,
    Done(u64, Arc<Result<Outcome, String>>),
    AskCreate,
    Create,
    Created(u64, Arc<Result<Created, String>>),
    Leave,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stage {
    Choosing,
    Confirming(Box<Review>),
    Creating,
    Finished { summary: String, notes: Vec<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RepairForm {
    serial: u64,
    pub(crate) target: BrokenTarget,
    from_list: bool,
    page: Option<PathBuf>,
    pub(crate) options: Option<RepairOptions>,
    pub(crate) stage: Stage,
    pub(crate) busy: Option<&'static str>,
    pub(crate) problem: Option<String>,
}

impl RepairForm {
    fn start(&mut self, work: &'static str) {
        self.busy = Some(work);
        self.problem = None;
    }

    fn stop(&mut self, problem: Option<String>) {
        self.busy = None;
        self.problem = problem;
    }

    fn picked(&self, index: usize) -> Option<voile_core::graph::Replacement> {
        self.options.as_ref()?.candidates.replacement(index)
    }
}

pub(super) fn repairing(message: RepairMessage) -> Message {
    links(LinkMessage::Repair(message))
}

fn work<T: Send + 'static>(
    run: impl FnOnce() -> Result<T, String> + Send + 'static,
    done: impl Fn(Arc<Result<T, String>>) -> RepairMessage + Send + 'static,
) -> Task<Message> {
    Task::perform(in_background(run), move |result| {
        let result = result.unwrap_or_else(|| Err(NO_WORKER.to_owned()));
        repairing(done(Arc::new(result)))
    })
}

impl Browser {
    pub(super) fn repairing(&mut self, message: RepairMessage) -> Task<Message> {
        match message {
            RepairMessage::Open { target, from_list } => self.open_repair(target, from_list),
            RepairMessage::Listed(serial, result) => {
                if let Some(form) = self.repair_form(serial) {
                    form.stop(result.as_ref().as_ref().err().cloned());
                    form.options = result.as_ref().as_ref().ok().cloned();
                }
                Task::none()
            }
            RepairMessage::Pick(index) => self.pick_replacement(index),
            RepairMessage::Planned(serial, result) => {
                self.repair_planned(serial, &result);
                Task::none()
            }
            RepairMessage::Include(index, include) => {
                if let Some(form) = self.idle_repair()
                    && let Stage::Confirming(review) = &mut form.stage
                {
                    review.include(index, include);
                }
                Task::none()
            }
            RepairMessage::Back => {
                if let Some(form) = self.idle_repair() {
                    form.stage = Stage::Choosing;
                    form.problem = None;
                }
                Task::none()
            }
            RepairMessage::Run => self.run_repair(),
            RepairMessage::Done(serial, result) => self.repaired(serial, &result),
            RepairMessage::AskCreate => {
                if let Some(form) = self.idle_repair() {
                    form.stage = Stage::Creating;
                    form.problem = None;
                }
                Task::none()
            }
            RepairMessage::Create => self.create_target(),
            RepairMessage::Created(serial, result) => self.target_created(serial, &result),
            RepairMessage::Leave => {
                self.leave_repair();
                Task::none()
            }
        }
    }

    pub(super) fn form(&mut self) -> Option<&mut RepairForm> {
        match &mut self.dialog {
            Some(Dialog::Repair(form)) => Some(form),
            _ => None,
        }
    }

    fn repair_form(&mut self, serial: u64) -> Option<&mut RepairForm> {
        self.form().filter(|form| form.serial == serial)
    }

    fn idle_repair(&mut self) -> Option<&mut RepairForm> {
        self.form().filter(|form| form.busy.is_none())
    }

    fn leave_repair(&mut self) {
        let from_list = self.form().is_some_and(|form| form.from_list);
        self.dialog = from_list.then_some(Dialog::Library);
    }

    fn registry(&self) -> Option<Registry> {
        self.libraries.registry().cloned()
    }

    fn open_repair(&mut self, target: BrokenTarget, from_list: bool) -> Task<Message> {
        self.organizer.close_context();
        let Some(registry) = self.registry() else {
            return Task::none();
        };
        let serial = self.links.next_serial();
        let page = self.active_document().map(|tab| tab.path().to_path_buf());
        let form = RepairForm {
            serial,
            target: target.clone(),
            from_list,
            page: page.filter(|_| !from_list),
            options: None,
            stage: Stage::Choosing,
            busy: Some("正在找相近的檔案或標題…"),
            problem: None,
        };
        let shown = self.show_dialog(Dialog::Repair(Box::new(form)));
        let listing = work(
            move || repair_options(&registry, &target).map_err(|error| error.to_string()),
            move |result| RepairMessage::Listed(serial, result),
        );
        shown.chain(listing)
    }

    fn pick_replacement(&mut self, index: usize) -> Task<Message> {
        let registry = self.registry();
        let Some(form) = self.idle_repair() else {
            return Task::none();
        };
        let (Some(registry), Some(replacement)) = (registry, form.picked(index)) else {
            return Task::none();
        };
        form.start("正在找出要更新的連結…");
        let (serial, target) = (form.serial, form.target.clone());
        work(
            move || {
                plan_repair(&registry, &target, &replacement).map_err(|error| error.to_string())
            },
            move |result| RepairMessage::Planned(serial, result),
        )
    }

    fn repair_planned(&mut self, serial: u64, result: &Result<RepairPlan, String>) {
        let Some(form) = self.repair_form(serial) else {
            return;
        };
        let page = form.page.clone();
        match result {
            Err(problem) => form.stop(Some(problem.clone())),
            Ok(plan) => {
                let review = Review::new(plan.clone(), page, |path| self.holds_changes(path));
                if let Some(form) = self.repair_form(serial) {
                    form.stop(None);
                    form.stage = Stage::Confirming(Box::new(review));
                }
            }
        }
    }

    fn run_repair(&mut self) -> Task<Message> {
        let registry = self.registry();
        let Some(form) = self.idle_repair() else {
            return Task::none();
        };
        let (Some(registry), Stage::Confirming(review)) = (registry, &form.stage) else {
            return Task::none();
        };
        let (serial, review) = (form.serial, review.clone());
        let (plan, left) = review.split(|path| self.holds_changes(path));
        if plan.edits.is_empty() {
            return Task::none();
        }
        if let Some(form) = self.form() {
            form.start("正在更新連結…");
        }
        work(
            move || {
                let report = repair(&registry, &plan).map_err(|error| error.to_string())?;
                Ok(Outcome { plan, report, left })
            },
            move |result| RepairMessage::Done(serial, result),
        )
    }

    fn repaired(&mut self, serial: u64, result: &Result<Outcome, String>) -> Task<Message> {
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(problem) => {
                match self.repair_form(serial) {
                    Some(form) => form.stop(Some(problem.clone())),
                    None => self.status = Some(Phrase::pending(format!("沒有修復連結：{problem}"))),
                }
                return Task::none();
            }
        };
        let written: Vec<PathBuf> = outcome
            .report
            .updated
            .iter()
            .map(|(path, _)| path.clone())
            .collect();
        self.refresh_written(&written);
        let summary = outcome.summary();
        self.status = Some(Phrase::pending(summary.clone()));
        let notes = outcome.notes();
        if let Some(form) = self.repair_form(serial) {
            if notes.is_empty() {
                self.leave_repair();
            } else {
                form.stop(None);
                form.stage = Stage::Finished { summary, notes };
            }
        }
        self.index_changed(outcome.plan.library.id())
    }

    fn create_target(&mut self) -> Task<Message> {
        let registry = self.registry();
        let Some(form) = self.idle_repair() else {
            return Task::none();
        };
        let Some(registry) = registry.filter(|_| form.stage == Stage::Creating) else {
            return Task::none();
        };
        form.start("正在建立…");
        let (serial, path) = (form.serial, form.target.path.clone());
        work(
            move || create_missing(&registry, &path).map_err(|error| error.to_string()),
            move |result| RepairMessage::Created(serial, result),
        )
    }

    fn target_created(&mut self, serial: u64, result: &Result<Created, String>) -> Task<Message> {
        match result {
            Ok(created) => {
                if self.repair_form(serial).is_some() {
                    self.dialog = None;
                }
                let indexed = self.index_changed(created.library.id());
                Task::batch([indexed, self.open_new_file(&created.path)])
            }
            Err(problem) => {
                match self.repair_form(serial) {
                    Some(form) => form.stop(Some(problem.clone())),
                    None => self.status = Some(Phrase::pending(format!("沒有建立文件：{problem}"))),
                }
                Task::none()
            }
        }
    }
}
