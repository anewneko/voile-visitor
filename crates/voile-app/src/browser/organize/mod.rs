mod area;
mod confirm;
mod confirm_view;
mod context;
mod form;
mod run;
mod view;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_context;

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use iced::{Point, Task};
use voile_core::document::Document;
use voile_core::library::Library;
use voile_core::organize::{Insertion, OrganizeReport, Reorganization};

use super::dialog::Dialog;
use super::{Browser, Message};
use crate::render::PageLayout;
use context::chosen_blocks;
use form::{Kind, Listed, MergeForm, MoveForm, SplitForm, Step};

pub(crate) use area::context_area;
pub(crate) use form::Organize;

const NO_DOCUMENT: &str = "沒有開啟的文件可以整理";
const NOT_IN_LIBRARY: &str =
    "只有書庫內的文件可以搬移段落、拆分或合併（按「⋯」→「書庫」登錄資料夾）";
const PROMPT_OPEN: &str = "請先處理分頁上的詢問卡片";
const EDITING: &str = "請先離開編輯（按 Esc），再搬移、拆分或合併";
const NO_SELECTION: &str = "請先選取要搬移的段落";
const NO_HEADINGS: &str = "這份文件沒有標題，無法拆分";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    Move { block: Option<usize>, section: bool },
    Split,
    Merge,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    WholeSection(bool),
    Filter(String),
    Target(PathBuf),
    NewFile(bool),
    NewPath(String),
    Insert(Insertion),
    Level(u8),
    Name(usize, String),
    Add(PathBuf),
    Remove(usize),
    Shift(usize, bool),
    Demote(bool),
    Redirect(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OrganizeMessage {
    Start(Start),
    Context {
        at: Point,
        y: f32,
    },
    Measured {
        at: Point,
        y: f32,
        layout: Option<PageLayout>,
    },
    CloseContext,
    Edit(Edit),
    Plan,
    Planned(Arc<Result<Reorganization, String>>),
    Back,
    Run,
    Done(Arc<Reorganization>, Arc<Result<OrganizeReport, String>>),
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Organizer {
    context: Option<(Point, Option<usize>)>,
}

impl Organizer {
    pub(crate) fn context_open(&self) -> bool {
        self.context.is_some()
    }

    pub(crate) fn close_context(&mut self) {
        self.context = None;
    }
}

pub(crate) fn organizing(message: OrganizeMessage) -> Message {
    Message::Organize(message)
}

impl Browser {
    pub(super) fn organize(&mut self, message: OrganizeMessage) -> Task<Message> {
        match message {
            OrganizeMessage::Start(start) => {
                self.organizer.context = None;
                self.start_organize(start)
            }
            OrganizeMessage::Context { at, y } => self.open_context(at, y),
            OrganizeMessage::Measured { at, y, layout } => {
                self.context_measured(at, y, layout.as_ref());
                Task::none()
            }
            OrganizeMessage::CloseContext => {
                self.organizer.context = None;
                Task::none()
            }
            OrganizeMessage::Edit(edit) => {
                self.edit_organize(edit);
                Task::none()
            }
            OrganizeMessage::Plan => self.plan_organize(),
            OrganizeMessage::Planned(plan) => {
                self.planned(&plan);
                Task::none()
            }
            OrganizeMessage::Back => {
                self.set_step(Step::Choose);
                Task::none()
            }
            OrganizeMessage::Run => self.run_organize(),
            OrganizeMessage::Done(plan, report) => self.organized(&plan, &report),
        }
    }

    pub(super) fn can_organize(&self) -> bool {
        self.organizable().is_ok()
    }

    fn organizable(&self) -> Result<(super::tab::TabId, PathBuf, PathBuf), &'static str> {
        let tab = self.active_document().ok_or(NO_DOCUMENT)?;
        let loaded = tab.content.loaded().ok_or(NO_DOCUMENT)?;
        if loaded.prompt.is_some() {
            return Err(PROMPT_OPEN);
        }
        if loaded.editor.is_editing() {
            return Err(EDITING);
        }
        let registry = self.libraries.registry().ok_or(NOT_IN_LIBRARY)?;
        let entry = registry.library_of(tab.path()).ok_or(NOT_IN_LIBRARY)?;
        Ok((tab.id, tab.path().to_path_buf(), entry.root().to_path_buf()))
    }

    fn start_organize(&mut self, start: Start) -> Task<Message> {
        let (tab, source, root) = match self.organizable() {
            Ok(found) => found,
            Err(reason) => {
                self.status = Some(reason.to_owned());
                return Task::none();
            }
        };
        if let Some(problem) = self.held(std::slice::from_ref(&source)) {
            self.status = Some(problem);
            return Task::none();
        }
        let Some(loaded) = self.active_tab().and_then(|tab| tab.content.loaded()) else {
            return Task::none();
        };
        let document = Document::new(loaded.document.source());
        let kind = match start {
            Start::Move { block, section } => {
                let Some(selected) = self.selected_blocks(block) else {
                    self.status = Some(NO_SELECTION.to_owned());
                    return Task::none();
                };
                let documents = self.library_documents();
                Kind::Move(MoveForm::new(
                    &document, selected, section, documents, &source, &root,
                ))
            }
            Start::Split => {
                let Some(form) = SplitForm::new(&document, &source) else {
                    self.status = Some(NO_HEADINGS.to_owned());
                    return Task::none();
                };
                Kind::Split(form)
            }
            Start::Merge => Kind::Merge(MergeForm::new(&source, self.library_documents())),
        };
        self.show_dialog(Dialog::Organize(Box::new(Organize {
            tab,
            source,
            root,
            kind,
            step: Step::Choose,
        })))
    }

    fn selected_blocks(&self, block: Option<usize>) -> Option<Range<usize>> {
        chosen_blocks(self.selection_range(), block)
    }

    fn selection_range(&self) -> Option<Range<usize>> {
        let loaded = self.active_tab()?.content.loaded()?;
        loaded.page.selection().map(|selection| {
            let (start, end) = selection.ordered();
            start.key.block..end.key.block + 1
        })
    }

    fn library_documents(&self) -> Vec<Listed> {
        let Some((registry, source)) = self
            .libraries
            .registry()
            .zip(self.active_document().map(|tab| tab.path().to_path_buf()))
        else {
            return Vec::new();
        };
        let Some(entry) = registry.library_of(&source) else {
            return Vec::new();
        };
        Library::open(entry, &registry.index_file(entry))
            .and_then(|library| library.documents())
            .map_or_default(|documents| documents.into_iter().map(Listed::from_indexed).collect())
    }

    fn organize_form(&mut self) -> Option<&mut Organize> {
        match self.dialog.as_mut()? {
            Dialog::Organize(organize) => Some(organize),
            Dialog::Settings(_) => None,
        }
    }

    fn set_step(&mut self, step: Step) {
        if let Some(organize) = self.organize_form() {
            organize.step = step;
        }
    }
}
