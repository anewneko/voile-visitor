use std::io;
use std::path::{Path, PathBuf};

use iced::{Task, Theme};
use voile_core::document::{Document, DocumentError};
use voile_core::draft::ContentHash;
use voile_core::link::{History, HistoryEntry, find_anchor, is_markdown_path};

use crate::conflict::Prompt;
use crate::editor;
use crate::render::Page;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TabId(pub(crate) u64);

pub(crate) struct Tab {
    pub(crate) id: TabId,
    pub(crate) history: History,
    pub(crate) content: Content,
    pub(crate) serial: u64,
}

pub(crate) enum Content {
    Page(Box<Loaded>),
    Missing,
    Failed(String),
}

pub(crate) struct Loaded {
    pub(crate) document: Document,
    pub(crate) page: Page,
    pub(crate) editor: editor::State,
    pub(crate) base: ContentHash,
    pub(crate) prompt: Option<Prompt>,
    pub(crate) draft_dirty: bool,
}

pub(crate) enum Restore<M> {
    Nothing,
    Scrolled(Task<M>),
    MissingAnchor(String),
}

impl Content {
    pub(crate) fn load(path: &Path, theme: &Theme) -> Self {
        if path.is_dir() {
            return Self::Failed("這是資料夾，不是 Markdown 檔案".to_owned());
        }
        if !path.exists() {
            return Self::Missing;
        }
        if !is_markdown_path(path) {
            return Self::Failed("不是 Markdown 檔案（副檔名須為 .md、.markdown 等）".to_owned());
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
                }))
            }
            Err(DocumentError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                Self::Missing
            }
            Err(error) => Self::Failed(error.to_string()),
        }
    }

    pub(crate) fn loaded(&self) -> Option<&Loaded> {
        match self {
            Self::Page(loaded) => Some(loaded),
            Self::Missing | Self::Failed(_) => None,
        }
    }

    pub(crate) fn loaded_mut(&mut self) -> Option<&mut Loaded> {
        match self {
            Self::Page(loaded) => Some(loaded),
            Self::Missing | Self::Failed(_) => None,
        }
    }
}

impl Loaded {
    pub(crate) fn replace_text(&mut self, text: String) {
        self.document.set_source(text);
        self.page.sync(&self.document);
        self.editor.sync_modified(&self.document);
    }
}

impl Tab {
    pub(crate) fn open(id: TabId, entry: HistoryEntry, theme: &Theme, serial: u64) -> Self {
        Self::with_history(id, History::new(entry), theme, serial)
    }

    pub(crate) fn with_history(id: TabId, history: History, theme: &Theme, serial: u64) -> Self {
        let content = Content::load(&history.current().path, theme);
        Self {
            id,
            history,
            content,
            serial,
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
        self.path().file_name().map_or_else(
            || self.path().display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub(crate) fn is_modified(&self) -> bool {
        self.content
            .loaded()
            .is_some_and(|loaded| loaded.editor.is_modified())
    }

    pub(crate) fn reload(&mut self, theme: &Theme, serial: u64) {
        self.content = Content::load(&self.history.current().path.clone(), theme);
        self.serial = serial;
    }

    pub(crate) fn restore<M: Send + 'static>(&self) -> Restore<M> {
        let Some(loaded) = self.content.loaded() else {
            return Restore::Nothing;
        };
        let entry = self.history.current();
        if let Some(position) = entry.position {
            return Restore::Scrolled(loaded.page.scroll_to_block(position.block, position.within));
        }
        match &entry.anchor {
            None => Restore::Scrolled(loaded.page.scroll_to_block(0, 0.0)),
            Some(anchor) => match find_anchor(&loaded.document, anchor) {
                Some(block) => Restore::Scrolled(loaded.page.scroll_to_block(block, 0.0)),
                None => Restore::MissingAnchor(anchor.clone()),
            },
        }
    }
}
