use std::io;
use std::path::{Path, PathBuf};

use iced::{Task, Theme};
use voile_core::disk::{PathKind, path_kind};
use voile_core::document::{Document, DocumentError};
use voile_core::draft::ContentHash;
use voile_core::link::{History, HistoryEntry, find_anchor};

use crate::browser::find::FindBar;
use crate::browser::loading::Loading;
use crate::browser::mode::Mode;
use crate::browser::saving::Saving;
use crate::conflict::Prompt;
use crate::editor;
use crate::i18n::Phrase;
use crate::i18n::window::{Bar, Problem};
use crate::render::Page;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TabId(pub(crate) u64);

pub(crate) struct Tab {
    pub(crate) id: TabId,
    pub(crate) history: History,
    pub(crate) content: Content,
    pub(crate) serial: u64,
    pub(crate) mode: Mode,
    pub(crate) find: FindBar,
    pub(crate) loading: Option<Loading>,
}

pub(crate) enum Content {
    Page(Box<Loaded>),
    Missing { draft: bool },
    Failed(Phrase),
    Blank,
    Waiting,
}

pub(crate) struct DraftWriting {
    pub(crate) ticket: u64,
    pub(crate) again: bool,
}

pub(crate) struct Loaded {
    pub(crate) document: Document,
    pub(crate) page: Page,
    pub(crate) editor: editor::State,
    pub(crate) base: ContentHash,
    pub(crate) prompt: Option<Prompt>,
    pub(crate) draft_dirty: bool,
    pub(crate) draft_writing: Option<DraftWriting>,
    pub(crate) draft_left: Option<PathBuf>,
    pub(crate) saving: Option<Saving>,
    pub(crate) saved_notice: Option<Phrase>,
    pub(crate) touched: u64,
    pub(crate) recheck: bool,
    pub(crate) quiet: bool,
}

pub(crate) enum Restore<M> {
    Nothing,
    Scrolled(Task<M>),
    MissingAnchor(String),
}

impl Content {
    pub(crate) fn load(entry: &HistoryEntry, theme: &Theme) -> Self {
        if entry.blank {
            return Self::Blank;
        }
        let path = entry.path.as_path();
        match path_kind(path) {
            PathKind::Folder => return Self::Failed(Problem::Folder.into()),
            PathKind::Missing => return Self::Missing { draft: false },
            PathKind::File => {}
        }
        if !entry.is_openable() {
            return Self::Failed(Problem::NotMarkdown.into());
        }
        match Document::open(path) {
            Ok(document) => {
                let page = Page::new(&document, theme);
                let editor = editor::State::new(&document);
                let base = ContentHash::of(document.source());
                Self::Page(Box::new(Loaded {
                    document,
                    page,
                    editor,
                    base,
                    prompt: None,
                    draft_dirty: false,
                    draft_writing: None,
                    draft_left: None,
                    saving: None,
                    saved_notice: None,
                    touched: 0,
                    recheck: false,
                    quiet: false,
                }))
            }
            Err(DocumentError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                Self::Missing { draft: false }
            }
            Err(DocumentError::InvalidUtf8 { .. }) => Self::Failed(Problem::NotText.into()),
            Err(error) => Self::Failed(error.into()),
        }
    }

    pub(crate) fn loaded(&self) -> Option<&Loaded> {
        match self {
            Self::Page(loaded) => Some(loaded),
            Self::Missing { .. } | Self::Failed(_) | Self::Blank | Self::Waiting => None,
        }
    }

    pub(crate) fn loaded_mut(&mut self) -> Option<&mut Loaded> {
        match self {
            Self::Page(loaded) => Some(loaded),
            Self::Missing { .. } | Self::Failed(_) | Self::Blank | Self::Waiting => None,
        }
    }
}

impl Loaded {
    fn arrive_at<M: Send + 'static>(&self, block: usize, within: f32) -> Task<M> {
        let shown = self.page.scroll_to_block(block, within);
        if block > 0 {
            return shown;
        }
        shown.chain(self.editor.reveal_arrival(&self.page).discard())
    }

    pub(crate) fn replace_text(&mut self, text: String) {
        self.document.set_source(text);
        self.page.sync(&self.document);
        self.editor.sync_modified(&self.document);
        self.editor.follow_source(&self.document);
    }
}

impl Tab {
    pub(crate) fn waiting(id: TabId, history: History, serial: u64) -> Self {
        Self {
            id,
            history,
            content: Content::Waiting,
            serial,
            mode: Mode::default(),
            find: FindBar::default(),
            loading: None,
        }
    }

    pub(crate) fn blank(id: TabId, serial: u64) -> Self {
        Self {
            content: Content::Blank,
            ..Self::waiting(id, History::new(HistoryEntry::blank()), serial)
        }
    }

    pub(crate) fn is_document(&self) -> bool {
        !self.is_blank()
    }

    pub(crate) fn is_locked(&self) -> bool {
        self.mode == Mode::Locked && self.is_document()
    }

    pub(crate) fn is_blank(&self) -> bool {
        matches!(self.content, Content::Blank)
    }

    pub(crate) fn location(&self) -> String {
        if self.is_blank() {
            Bar::NewTab.to_string()
        } else {
            self.path().display().to_string()
        }
    }

    pub(crate) fn address(&self) -> String {
        if self.is_slow() {
            self.heading_to().current().path.display().to_string()
        } else if self.is_blank() {
            String::new()
        } else {
            self.path().display().to_string()
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.history.current().path
    }

    pub(crate) fn base_dir(&self) -> PathBuf {
        self.path()
            .parent()
            .map_or_else(PathBuf::new, Path::to_path_buf)
    }

    pub(crate) fn title(&self) -> String {
        if self.is_blank() {
            return Bar::NewTab.to_string();
        }
        self.path().file_name().map_or_else(
            || self.path().display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub(crate) fn is_modified(&self) -> bool {
        self.content.loaded().is_some_and(Loaded::is_unsaved)
    }

    pub(crate) fn restore<M: Send + 'static>(&self) -> Restore<M> {
        let Some(loaded) = self.content.loaded() else {
            return Restore::Nothing;
        };
        let entry = self.history.current();
        if let Some(position) = entry.position {
            return Restore::Scrolled(loaded.arrive_at(position.block, position.within));
        }
        match &entry.anchor {
            None => Restore::Scrolled(loaded.page.scroll_to_block(0, 0.0)),
            Some(anchor) => match find_anchor(&loaded.document, anchor) {
                Some(block) => Restore::Scrolled(loaded.arrive_at(block, 0.0)),
                None => Restore::MissingAnchor(anchor.clone()),
            },
        }
    }
}
