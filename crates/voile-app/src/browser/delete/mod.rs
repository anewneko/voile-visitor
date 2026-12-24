mod view;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::delete::{DeletePlan, delete, plan_delete};
use voile_core::language::Reason;
use voile_core::watch::same_path;

use super::dialog::Dialog;
use super::links::DELETING;
use super::search::in_background;
use super::sidebar::chosen::TreeItem;
use super::watching::is_within;
use super::{Browser, Message};
use crate::i18n::Phrase;
pub(super) use view::delete_view;

const FAILED: &str = "無法啟動背景工作";
const PROMPT_OPEN: &str = "請先處理分頁上的詢問卡片";

type Deleted = Result<Option<Reason>, String>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DeleteMessage {
    Ask(TreeItem),
    Planned(PathBuf, Arc<Result<DeletePlan, String>>),
    Confirm,
    Done(TreeItem, Arc<Deleted>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeleteForm {
    pub(crate) item: TreeItem,
    pub(crate) plan: Option<DeletePlan>,
    pub(crate) problem: Option<String>,
    pub(crate) running: bool,
}

impl Browser {
    pub(super) fn deleting(&mut self, message: DeleteMessage) -> Task<Message> {
        match message {
            DeleteMessage::Ask(item) => self.ask_to_delete(item),
            DeleteMessage::Planned(path, plan) => {
                if let Some(form) = self.delete_form(&path) {
                    match plan.as_ref() {
                        Ok(plan) => form.plan = Some(plan.clone()),
                        Err(problem) => form.problem = Some(format!("無法刪除：{problem}")),
                    }
                }
                Task::none()
            }
            DeleteMessage::Confirm => self.confirm_delete(),
            DeleteMessage::Done(item, result) => {
                self.resting = None;
                self.deleted(&item, &result)
            }
        }
    }

    fn delete_form(&mut self, path: &Path) -> Option<&mut DeleteForm> {
        match &mut self.dialog {
            Some(Dialog::Delete(form)) if form.item.path() == path => Some(form),
            _ => None,
        }
    }

    pub(super) fn refuses_change(&self, item: &TreeItem, action: &str) -> Option<String> {
        let asking = self.tabs.iter().any(|tab| {
            let loaded = tab.content.loaded();
            is_within(tab.path(), item.path())
                && loaded.is_some_and(|loaded| loaded.prompt.is_some())
                && !tab.is_modified()
        });
        self.unsaved(&[item.path().to_path_buf()], action)
            .or_else(|| asking.then(|| format!("{PROMPT_OPEN}，再{action}")))
    }

    fn ask_to_delete(&mut self, item: TreeItem) -> Task<Message> {
        if self.dialog.is_some() {
            return Task::none();
        }
        self.close_menus();
        if let Some(problem) = self.refuses_change(&item, DELETING) {
            self.status = Some(Phrase::pending(problem));
            return Task::none();
        }
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        let path = item.path().to_path_buf();
        let shown = self.show_dialog(Dialog::Delete(DeleteForm {
            item,
            plan: None,
            problem: None,
            running: false,
        }));
        let target = path.clone();
        let planned = Task::perform(
            in_background(move || {
                plan_delete(&registry, &target).map_err(|error| error.to_string())
            }),
            move |plan| {
                let plan = plan.unwrap_or_else(|| Err(FAILED.to_owned()));
                Message::Delete(DeleteMessage::Planned(path.clone(), Arc::new(plan)))
            },
        );
        Task::batch([shown, planned])
    }

    fn confirm_delete(&mut self) -> Task<Message> {
        let item = match &self.dialog {
            Some(Dialog::Delete(form)) if form.plan.is_some() && !form.running => form.item.clone(),
            _ => return Task::none(),
        };
        let refused = self.refuses_change(&item, DELETING);
        let registry = self.libraries.registry().cloned();
        let Some(form) = self.delete_form(item.path()) else {
            return Task::none();
        };
        form.problem = refused;
        let Some(registry) = registry.filter(|_| form.problem.is_none()) else {
            return Task::none();
        };
        form.running = true;
        if let TreeItem::Folder(path) = &item {
            self.resting = Some(path.clone());
        }
        let bin = self.recycle;
        let path = item.path().to_path_buf();
        Task::perform(
            in_background(move || delete(&registry, &path, bin).map_err(|error| error.to_string())),
            move |result| {
                let result = result.unwrap_or_else(|| Err(FAILED.to_owned()));
                Message::Delete(DeleteMessage::Done(item.clone(), Arc::new(result)))
            },
        )
    }

    fn deleted(&mut self, item: &TreeItem, result: &Deleted) -> Task<Message> {
        let path = item.path();
        let checked = self.check_within(path);
        match result {
            Ok(index_problem) => {
                if self.delete_form(path).is_some() {
                    self.dialog = None;
                }
                if self
                    .sidebar
                    .chosen()
                    .is_some_and(|chosen| same_path(chosen.path(), path))
                {
                    self.sidebar.unchoose();
                }
                let later = index_problem.as_ref().map_or_else(String::new, |problem| {
                    format!("；書庫索引稍後才會更新（{problem}）")
                });
                self.status = Some(Phrase::pending(format!(
                    "已移到資源回收筒：{}{later}",
                    path.display()
                )));
            }
            Err(problem) => {
                let problem = format!("沒有刪除：{problem}");
                match self.delete_form(path) {
                    Some(form) => {
                        form.running = false;
                        form.problem = Some(problem);
                    }
                    None => self.status = Some(Phrase::pending(problem)),
                }
            }
        }
        let library = self
            .libraries
            .registry()
            .and_then(|registry| registry.library_of(path))
            .map(|entry| entry.id().clone());
        let refreshed = library.map_or_else(Task::none, |id| self.index_changed(&id));
        Task::batch([checked, refreshed])
    }
}
