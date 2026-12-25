mod area;
mod confirm;
mod confirm_view;
mod context;
mod form;
mod place;
mod run;
mod view;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_context;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::{Point, Task};
use voile_core::document::Document;
use voile_core::library::Library;
use voile_core::organize::{Insertion, OrganizeReport, Reorganization};
use voile_core::watch::same_path;

use super::dialog::Dialog;
use super::mode::Mode;
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::organize::Refusal;
use crate::render::PageLayout;
use context::chosen_blocks;
use form::{Kind, Listed, MergeForm, MoveForm, SplitForm};

pub(crate) use area::context_area;
pub(crate) use form::{Organize, Step};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Start {
    Move { block: Option<usize>, section: bool },
    Split,
    Merge,
    MergeFrom(Vec<PathBuf>),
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
    ContextKey,
    Context {
        at: Point,
        y: f32,
        by_key: bool,
    },
    Measured {
        at: Point,
        y: f32,
        by_key: bool,
        on_editor: bool,
        link: Option<(usize, usize)>,
        layout: Option<PageLayout>,
    },
    CloseContext,
    Edit(Edit),
    Plan,
    Planned(Arc<Result<Reorganization, Phrase>>),
    Back,
    Run,
    Done(Arc<Reorganization>, Arc<Result<OrganizeReport, Phrase>>),
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Organizer {
    pub(super) context: Option<(Point, Option<usize>)>,
    on_editor: bool,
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
            OrganizeMessage::ContextKey => self.context_key(),
            OrganizeMessage::Context { at, y, by_key } => self.open_context(at, y, by_key),
            OrganizeMessage::Measured {
                at,
                y,
                by_key,
                on_editor,
                link,
                layout,
            } => {
                self.organizer.on_editor = on_editor;
                self.prepare_repair(link);
                self.context_measured(at, y, by_key, layout.as_ref());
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

    fn organizable(&self) -> Result<(super::tab::TabId, PathBuf, PathBuf), Refusal> {
        let tab = self.active_document().ok_or(Refusal::NoDocument)?;
        let loaded = tab.content.loaded().ok_or(Refusal::NoDocument)?;
        if loaded.prompt.is_some() {
            return Err(Refusal::PromptOpen);
        }
        if tab.mode == Mode::Source {
            return Err(Refusal::Source);
        }
        if loaded.editor.is_editing() {
            return Err(Refusal::Editing);
        }
        let registry = self.libraries.registry().ok_or(Refusal::NotInLibrary)?;
        let entry = registry
            .library_of(tab.path())
            .ok_or(Refusal::NotInLibrary)?;
        Ok((tab.id, tab.path().to_path_buf(), entry.root().to_path_buf()))
    }

    fn start_organize(&mut self, start: Start) -> Task<Message> {
        let opened = match start {
            Start::MergeFrom(paths) => self.merge_from(&paths),
            start => self.organize_here(&start),
        };
        match opened {
            Ok(organize) => self.show_dialog(Dialog::Organize(Box::new(organize))),
            Err(reason) => {
                self.status = Some(reason);
                Task::none()
            }
        }
    }

    fn organize_here(&self, start: &Start) -> Result<Organize, Phrase> {
        let (tab, source, root) = self.organizable()?;
        if let Some(problem) = self.held(std::slice::from_ref(&source)) {
            return Err(problem);
        }
        let loaded = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .ok_or(Refusal::NoDocument)?;
        let document = Document::new(loaded.document.source());
        let kind = match *start {
            Start::Move { block, section } => {
                let selected = self.selected_blocks(block).ok_or(Refusal::NoSelection)?;
                let documents = self.library_documents(&source);
                Kind::Move(MoveForm::new(
                    &document, selected, section, documents, &source, &root,
                ))
            }
            Start::Split => {
                Kind::Split(SplitForm::new(&document, &source).ok_or(Refusal::NoHeadings)?)
            }
            Start::Merge | Start::MergeFrom(_) => {
                Kind::Merge(MergeForm::new(&source, self.library_documents(&source)))
            }
        };
        Ok(Organize {
            tab: Some(tab),
            source,
            root,
            kind,
            step: Step::Choose,
        })
    }

    fn merge_from(&self, paths: &[PathBuf]) -> Result<Organize, Phrase> {
        let [source, rest @ ..] = paths else {
            return Err(Refusal::TooFew.into());
        };
        if rest.is_empty() {
            return Err(Refusal::TooFew.into());
        }
        let registry = self.libraries.registry().ok_or(Refusal::NotInLibrary)?;
        let entry = registry.library_of(source).ok_or(Refusal::NotInLibrary)?;
        if rest
            .iter()
            .any(|path| registry.library_of(path) != Some(entry))
        {
            return Err(Refusal::OtherLibrary.into());
        }
        if let Some(reason) = self.busy(paths) {
            return Err(reason.into());
        }
        if let Some(problem) = self.held(paths) {
            return Err(problem);
        }
        let mut form = MergeForm::new(source, self.library_documents(source));
        for path in rest {
            form.add(path);
        }
        Ok(Organize {
            tab: None,
            source: source.clone(),
            root: entry.root().to_path_buf(),
            kind: Kind::Merge(form),
            step: Step::Choose,
        })
    }

    fn busy(&self, paths: &[PathBuf]) -> Option<Refusal> {
        let open = self
            .tabs
            .iter()
            .filter(|tab| tab.is_document() && paths.iter().any(|path| same_path(path, tab.path())))
            .filter_map(|tab| Some((tab.mode, tab.content.loaded()?)));
        for (mode, loaded) in open {
            if loaded.prompt.is_some() {
                return Some(Refusal::PromptOpen);
            }
            if mode == Mode::Source {
                return Some(Refusal::Source);
            }
            if loaded.editor.is_editing() {
                return Some(Refusal::Editing);
            }
        }
        None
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

    fn library_documents(&self, source: &Path) -> Vec<Listed> {
        let Some(registry) = self.libraries.registry() else {
            return Vec::new();
        };
        let Some(entry) = registry.library_of(source) else {
            return Vec::new();
        };
        Library::open(entry, &registry.index_file(entry))
            .and_then(|library| library.documents())
            .map_or_default(|documents| documents.into_iter().map(Listed::from_indexed).collect())
    }

    fn organize_form(&mut self) -> Option<&mut Organize> {
        match self.dialog.as_mut()? {
            Dialog::Organize(organize) => Some(organize),
            _ => None,
        }
    }

    fn set_step(&mut self, step: Step) {
        if let Some(organize) = self.organize_form() {
            organize.step = step;
        }
    }
}
