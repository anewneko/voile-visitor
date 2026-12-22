use std::io;
use std::path::{Path, PathBuf};

use iced::{Task, Theme};
use voile_core::document::{Document, DocumentError};
use voile_core::draft::ContentHash;
use voile_core::link::{History, HistoryEntry, find_anchor};

use crate::browser::bookmarks::Pane;
use crate::browser::find::FindBar;
use crate::browser::outline::OutlinePage;
use crate::browser::search::SearchPage;
use crate::conflict::Prompt;
use crate::editor;
use crate::render::Page;

const LIBRARY_TITLE: &str = "書庫";
const LIBRARY_HINT: &str = "書庫：登錄的資料夾與索引狀態";
pub(crate) const BLANK_TITLE: &str = "新分頁";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TabId(pub(crate) u64);

pub(crate) struct Tab {
    pub(crate) id: TabId,
    pub(crate) history: History,
    pub(crate) content: Content,
    pub(crate) serial: u64,
    pub(crate) locked: bool,
    pub(crate) find: FindBar,
}

pub(crate) enum Content {
    Page(Box<Loaded>),
    Missing { draft: bool },
    Failed(String),
    Library,
    Search(Box<SearchPage>),
    Blank,
    Bookmarks(Pane),
    Outline(Box<OutlinePage>),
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
    pub(crate) fn load(entry: &HistoryEntry, theme: &Theme) -> Self {
        if entry.blank {
            return Self::Blank;
        }
        let path = entry.path.as_path();
        if path.is_dir() {
            return Self::Failed("這是資料夾，不是 Markdown 檔案".to_owned());
        }
        if !path.exists() {
            return Self::Missing { draft: false };
        }
        if !entry.is_openable() {
            return Self::Failed(
                "連結指向的不是 Markdown 檔案（副檔名須為 .md、.markdown 等）。\
                 要以 Markdown 顯示，請用「開啟檔案」或拖進視窗。"
                    .to_owned(),
            );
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
                Self::Missing { draft: false }
            }
            Err(DocumentError::InvalidUtf8 { .. }) => Self::Failed(
                "內容不是 UTF-8 文字，可能是圖片、執行檔等二進位檔案，或使用其他編碼（例如 Big5）。"
                    .to_owned(),
            ),
            Err(error) => Self::Failed(error.to_string()),
        }
    }

    pub(crate) fn loaded(&self) -> Option<&Loaded> {
        match self {
            Self::Page(loaded) => Some(loaded),
            Self::Missing { .. }
            | Self::Failed(_)
            | Self::Library
            | Self::Search(_)
            | Self::Blank
            | Self::Bookmarks(_)
            | Self::Outline(_) => None,
        }
    }

    pub(crate) fn loaded_mut(&mut self) -> Option<&mut Loaded> {
        match self {
            Self::Page(loaded) => Some(loaded),
            Self::Missing { .. }
            | Self::Failed(_)
            | Self::Library
            | Self::Search(_)
            | Self::Blank
            | Self::Bookmarks(_)
            | Self::Outline(_) => None,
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
        let content = Content::load(history.current(), theme);
        Self {
            id,
            history,
            content,
            serial,
            locked: false,
            find: FindBar::default(),
        }
    }

    pub(crate) fn library(id: TabId, serial: u64) -> Self {
        Self {
            id,
            history: History::new(HistoryEntry::new(PathBuf::new(), None)),
            content: Content::Library,
            serial,
            locked: false,
            find: FindBar::default(),
        }
    }

    pub(crate) fn blank(id: TabId, serial: u64) -> Self {
        Self {
            content: Content::Blank,
            history: History::new(HistoryEntry::blank()),
            ..Self::library(id, serial)
        }
    }

    pub(crate) fn search(id: TabId, serial: u64, page: SearchPage) -> Self {
        Self {
            content: Content::Search(Box::new(page)),
            ..Self::library(id, serial)
        }
    }

    pub(crate) fn bookmarks(id: TabId, serial: u64, pane: Pane) -> Self {
        Self {
            content: Content::Bookmarks(pane),
            ..Self::library(id, serial)
        }
    }

    pub(crate) fn outline(id: TabId, serial: u64, page: OutlinePage) -> Self {
        Self {
            content: Content::Outline(Box::new(page)),
            ..Self::library(id, serial)
        }
    }

    pub(crate) fn outline_page(&self) -> Option<&OutlinePage> {
        match &self.content {
            Content::Outline(page) => Some(page),
            _ => None,
        }
    }

    pub(crate) fn outline_page_mut(&mut self) -> Option<&mut OutlinePage> {
        match &mut self.content {
            Content::Outline(page) => Some(page),
            _ => None,
        }
    }

    pub(crate) fn is_library(&self) -> bool {
        matches!(self.content, Content::Library)
    }

    pub(crate) fn is_bookmarks(&self) -> bool {
        matches!(self.content, Content::Bookmarks(_))
    }

    pub(crate) fn search_page(&self) -> Option<&SearchPage> {
        match &self.content {
            Content::Search(page) => Some(page),
            _ => None,
        }
    }

    pub(crate) fn search_page_mut(&mut self) -> Option<&mut SearchPage> {
        match &mut self.content {
            Content::Search(page) => Some(page),
            _ => None,
        }
    }

    pub(crate) fn is_document(&self) -> bool {
        !matches!(
            self.content,
            Content::Library
                | Content::Search(_)
                | Content::Blank
                | Content::Bookmarks(_)
                | Content::Outline(_)
        )
    }

    pub(crate) fn is_blank(&self) -> bool {
        matches!(self.content, Content::Blank)
    }

    pub(crate) fn keeps_history(&self) -> bool {
        !matches!(
            self.content,
            Content::Library | Content::Search(_) | Content::Bookmarks(_) | Content::Outline(_)
        )
    }

    pub(crate) fn location(&self) -> String {
        match &self.content {
            Content::Library => LIBRARY_HINT.to_owned(),
            Content::Blank => BLANK_TITLE.to_owned(),
            Content::Search(page) => page.hint(),
            Content::Bookmarks(pane) => pane.hint().to_owned(),
            Content::Outline(page) => page.hint(),
            _ => self.path().display().to_string(),
        }
    }

    pub(crate) fn address(&self) -> String {
        match &self.content {
            Content::Search(page) => page.text.clone(),
            Content::Blank | Content::Bookmarks(_) | Content::Outline(_) => String::new(),
            _ => self.path().display().to_string(),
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
        match &self.content {
            Content::Library => return LIBRARY_TITLE.to_owned(),
            Content::Search(page) => return page.title(),
            Content::Blank => return BLANK_TITLE.to_owned(),
            Content::Bookmarks(pane) => return pane.title().to_owned(),
            Content::Outline(page) => return page.title(),
            _ => {}
        }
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
        if !self.keeps_history() {
            return;
        }
        self.content = Content::load(self.history.current(), theme);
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
