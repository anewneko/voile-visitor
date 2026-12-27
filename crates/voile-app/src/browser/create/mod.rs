mod view;

use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::{Id, operation};
use voile_core::create::{CreateError, create_document, create_document_at, create_folder};
use voile_core::watch::same_path;

use super::dialog::Dialog;
use super::library::Status;
use super::mode::Mode;
use super::tab::Tab;
use super::tabs::absolute_path;
use super::{Browser, Message};
use crate::editor::{self, EDITOR_ID};
use crate::i18n::{Phrase, create as words};
pub(super) use view::create_view;

const FILTER: [&str; 2] = ["md", "markdown"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NewKind {
    Document,
    Folder,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CreateMessage {
    Choose,
    Chosen(Option<PathBuf>),
    Ask(NewKind, PathBuf),
    Name(String),
    Submit,
    Begin(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CreateForm {
    pub(crate) kind: NewKind,
    pub(crate) folder: PathBuf,
    pub(crate) name: String,
    pub(crate) problem: Option<Phrase>,
}

impl CreateForm {
    fn create(&self) -> Result<PathBuf, CreateError> {
        match self.kind {
            NewKind::Document => create_document(&self.folder, &self.name),
            NewKind::Folder => create_folder(&self.folder, &self.name),
        }
    }
}

pub(super) fn input_id() -> Id {
    Id::new("create-name")
}

impl Browser {
    pub(super) fn creating(&mut self, message: CreateMessage) -> Task<Message> {
        match message {
            CreateMessage::Choose => self.choose_new_file(),
            CreateMessage::Chosen(Some(path)) => self.create_chosen(&path),
            CreateMessage::Chosen(None) => Task::none(),
            CreateMessage::Ask(kind, folder) => self
                .show_dialog(Dialog::Create(CreateForm {
                    kind,
                    folder,
                    name: String::new(),
                    problem: None,
                }))
                .chain(operation::focus(input_id())),
            CreateMessage::Name(name) => {
                if let Some(Dialog::Create(form)) = &mut self.dialog {
                    form.name = name;
                    form.problem = None;
                }
                Task::none()
            }
            CreateMessage::Submit => self.submit_name(),
            CreateMessage::Begin(path) => self.begin_new_file(&path),
        }
    }

    fn submit_name(&mut self) -> Task<Message> {
        let Some(Dialog::Create(form)) = &mut self.dialog else {
            return Task::none();
        };
        let kind = form.kind;
        match form.create() {
            Ok(path) => {
                self.dialog = None;
                match kind {
                    NewKind::Document => self.open_new_file(&path),
                    NewKind::Folder => self.folder_created(path),
                }
            }
            Err(error) => {
                form.problem = Some(error.into());
                operation::focus(input_id())
            }
        }
    }

    fn create_chosen(&mut self, path: &Path) -> Task<Message> {
        match create_document_at(&absolute_path(path)) {
            Ok(path) => {
                self.dialog = None;
                self.open_new_file(&path)
            }
            Err(error) => {
                self.status = Some(
                    words::Notice::Failed {
                        error: error.into(),
                    }
                    .into(),
                );
                Task::none()
            }
        }
    }

    pub(super) fn open_new_file(&mut self, path: &Path) -> Task<Message> {
        self.status = None;
        self.sidebar.expect(path);
        let checked = self.check(path, 0);
        let begin = Message::Create(CreateMessage::Begin(path.to_path_buf()));
        checked
            .chain(self.open_here(path.to_path_buf()))
            .chain(Task::done(begin))
    }

    fn begin_new_file(&mut self, path: &Path) -> Task<Message> {
        if self.is_opening(path) {
            self.creating = Some(path.to_path_buf());
            return Task::none();
        }
        let created = path.display().to_string();
        let notice = self.status.take();
        let opened = self
            .active_document()
            .filter(|tab| same_path(tab.path(), path))
            .map(|tab| (tab.id, tab.mode, tab.content.loaded().is_some()));
        let Some((id, mode, true)) = opened else {
            let notice = match notice {
                Some(reason) => words::Notice::CreatedNotOpenedBecause {
                    path: created,
                    reason,
                },
                None => words::Notice::CreatedNotOpened { path: created },
            };
            self.status = Some(notice.into());
            return Task::none();
        };
        let task = match mode {
            Mode::Edit => self.edit_from_end(id),
            Mode::Locked => Task::none(),
            Mode::Source => operation::focus(EDITOR_ID),
        };
        self.status = Some(match notice {
            Some(notice) => notice,
            None if mode == Mode::Locked => words::Notice::CreatedLocked { path: created }.into(),
            None => words::Notice::Created { path: created }.into(),
        });
        task
    }

    fn edit_from_end(&mut self, id: super::tab::TabId) -> Task<Message> {
        let wrap = self.editor_message(id);
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        let Some(loaded) = tab
            .content
            .loaded_mut()
            .filter(|loaded| loaded.prompt.is_none())
        else {
            return Task::none();
        };
        let end = loaded.document.source().len();
        if end == 0 {
            return self.edit_in(id, editor::Message::OpenEmpty);
        }
        tab.find.hide();
        loaded
            .editor
            .resume(&loaded.document, &loaded.page, end)
            .map(wrap)
    }

    fn choose_new_file(&self) -> Task<Message> {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(words::Create::Document.to_string())
            .add_filter("Markdown", &FILTER)
            .set_file_name(words::Create::SuggestedName.to_string());
        if let Some(folder) = self.new_file_folder() {
            dialog = dialog.set_directory(folder);
        }
        Task::perform(
            async move {
                let chosen = dialog.save_file().await;
                chosen.map(|file| file.path().to_path_buf())
            },
            |chosen| Message::Create(CreateMessage::Chosen(chosen)),
        )
    }

    pub(super) fn new_file_folder(&self) -> Option<PathBuf> {
        if let Some(folder) = self.active_document().map(Tab::base_dir)
            && folder.is_dir()
        {
            return Some(folder);
        }
        let usable =
            |status: &Status| !matches!(status, Status::Unavailable { .. } | Status::Failed(_));
        self.libraries
            .entries()
            .iter()
            .find(|entry| usable(self.libraries.status(entry.id())) && entry.root().is_dir())
            .map(|entry| entry.root().to_path_buf())
    }
}
