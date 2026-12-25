mod view;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::delete::{DeletePlan, delete, plan_delete};
use voile_core::language::Reason;
use voile_core::watch::same_path;

use super::dialog::Dialog;
use super::links::Change;
use super::search::in_background;
use super::sidebar::chosen::TreeItem;
use super::watching::is_within;
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::common::{Blocked, Common};
use crate::i18n::delete::Notice;
pub(super) use view::delete_view;

type Deleted = Result<Option<Reason>, Phrase>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DeleteMessage {
    Ask(TreeItem),
    Planned(PathBuf, Arc<Result<DeletePlan, Phrase>>),
    Confirm,
    Done(TreeItem, Arc<Deleted>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeleteForm {
    pub(crate) item: TreeItem,
    pub(crate) plan: Option<DeletePlan>,
    pub(crate) problem: Option<Phrase>,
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
                        Err(error) => {
                            let error = error.clone();
                            form.problem = Some(Notice::CannotDelete { error }.into());
                        }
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

    pub(super) fn refuses_change(
        &self,
        item: &TreeItem,
        change: Change,
        by_prompt: Blocked,
    ) -> Option<Phrase> {
        let asking = self.tabs.iter().any(|tab| {
            let loaded = tab.content.loaded();
            is_within(tab.path(), item.path())
                && loaded.is_some_and(|loaded| loaded.prompt.is_some())
                && !tab.is_modified()
        });
        self.unsaved(&[item.path().to_path_buf()], change)
            .or_else(|| asking.then(|| by_prompt.into()))
    }

    fn ask_to_delete(&mut self, item: TreeItem) -> Task<Message> {
        if self.dialog.is_some() {
            return Task::none();
        }
        self.close_menus();
        if let Some(problem) =
            self.refuses_change(&item, Change::Delete, Blocked::PromptBeforeDelete)
        {
            self.status = Some(problem);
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
            in_background(move || plan_delete(&registry, &target).map_err(Phrase::from)),
            move |plan| {
                let plan = plan.unwrap_or_else(|| Err(Common::NoBackground.into()));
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
        let refused = self.refuses_change(&item, Change::Delete, Blocked::PromptBeforeDelete);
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
            in_background(move || delete(&registry, &path, bin).map_err(Phrase::from)),
            move |result| {
                let result = result.unwrap_or_else(|| Err(Common::NoBackground.into()));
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
                let path = path.display().to_string();
                let notice = match index_problem.clone() {
                    Some(error) => Notice::DeletedIndexLater {
                        path,
                        error: error.into(),
                    },
                    None => Notice::Deleted { path },
                };
                self.status = Some(notice.into());
            }
            Err(error) => {
                let error = error.clone();
                let problem = Notice::NotDeleted { error }.into();
                match self.delete_form(path) {
                    Some(form) => {
                        form.running = false;
                        form.problem = Some(problem);
                    }
                    None => self.status = Some(problem),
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
