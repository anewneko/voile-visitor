mod open;
mod store;
mod tab;
mod view;

#[cfg(test)]
pub(in crate::browser) use view::ago;

use std::collections::HashSet;
use std::path::PathBuf;

use iced::Task;
use voile_core::bookmarks::{Bookmark, BookmarkList, BookmarkStore, Visit, VisitLog, now};

use super::tab::{Tab, TabId};
use super::{Browser, Message};
use crate::render::PageLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pane {
    #[default]
    Bookmarks,
    Visits,
}

impl Pane {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Bookmarks => "書籤",
            Self::Visits => "閱讀紀錄",
        }
    }

    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Bookmarks => "書籤：加入書籤的文件",
            Self::Visits => "閱讀紀錄：最近讀過的文件",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BookmarkMessage {
    Toggle,
    Measured(TabId, Option<PageLayout>),
    Open(Pane),
    Show(Pane),
    Filter(String),
    Pick {
        pane: Pane,
        path: PathBuf,
        background: bool,
    },
    Remove {
        pane: Pane,
        path: PathBuf,
    },
    RemoveMissing(Pane),
    Clear,
    ConfirmClear(bool),
}

#[derive(Debug, Default)]
pub(crate) struct Bookmarks {
    list_store: Option<BookmarkStore>,
    visits_store: Option<BookmarkStore>,
    pub(crate) list: BookmarkList,
    pub(crate) visits: VisitLog,
    problem: Option<String>,
    filter: String,
    pub(crate) missing: HashSet<PathBuf>,
    confirm_clear: bool,
    noted: Option<(TabId, PathBuf)>,
    shown: bool,
}

fn bookmark(message: BookmarkMessage) -> Message {
    Message::Bookmarks(message)
}

impl Browser {
    pub(super) fn bookmarking(&mut self, message: BookmarkMessage) -> Task<Message> {
        match message {
            BookmarkMessage::Toggle => self.toggle_bookmark(),
            BookmarkMessage::Measured(id, layout) => {
                self.add_bookmark(id, layout.as_ref());
                Task::none()
            }
            BookmarkMessage::Open(pane) => self.open_bookmark_tab(pane),
            BookmarkMessage::Show(pane) => {
                self.show_pane(pane);
                Task::none()
            }
            BookmarkMessage::Filter(text) => {
                self.bookmarks.filter = text;
                Task::none()
            }
            BookmarkMessage::Pick {
                pane,
                path,
                background,
            } => self.pick(pane, &path, background),
            BookmarkMessage::Remove { pane, path } => {
                self.remove_entry(pane, &path);
                Task::none()
            }
            BookmarkMessage::RemoveMissing(pane) => {
                self.remove_missing(pane);
                Task::none()
            }
            BookmarkMessage::Clear => {
                self.bookmarks.confirm_clear = !self.bookmarks.visits.is_empty();
                Task::none()
            }
            BookmarkMessage::ConfirmClear(confirmed) => {
                self.bookmarks.confirm_clear = false;
                if confirmed {
                    self.bookmarks.visits.clear();
                    self.save_visits();
                    self.status = Some("已清除閱讀紀錄".to_owned());
                }
                Task::none()
            }
        }
    }

    pub(super) fn track_reading(&mut self) {
        let showing = self.active_tab().is_some_and(Tab::is_bookmarks);
        if showing && !self.bookmarks.shown {
            self.bookmarks.check_missing();
        }
        self.bookmarks.shown = showing;
        let Some((id, path, visit)) = self.active_tab().and_then(|tab| {
            let loaded = tab.content.loaded()?;
            let noted = self.bookmarks.noted.as_ref();
            if noted.is_some_and(|(id, path)| *id == tab.id && path == tab.path()) {
                return None;
            }
            let path = tab.path().to_path_buf();
            let visit = Visit::new(path.clone(), &loaded.document, now());
            Some((tab.id, path, visit))
        }) else {
            if self
                .active_tab()
                .is_none_or(|tab| tab.content.loaded().is_none())
            {
                self.bookmarks.noted = None;
            }
            return;
        };
        self.bookmarks.noted = Some((id, path));
        self.bookmarks.visits.record(visit);
        self.save_visits();
    }

    pub(in crate::browser) fn is_bookmarked(&self) -> Option<bool> {
        let tab = self.active_document()?;
        tab.content.loaded()?;
        Some(self.bookmarks.list.contains(tab.path()))
    }

    fn toggle_bookmark(&mut self) -> Task<Message> {
        let Some(tab) = self.active_document() else {
            return Task::none();
        };
        let Some(loaded) = tab.content.loaded() else {
            self.status = Some("這份文件沒有開啟，無法加入書籤".to_owned());
            return Task::none();
        };
        let path = tab.path().to_path_buf();
        let id = tab.id;
        if let Some(removed) = self.bookmarks.list.get(&path).cloned() {
            self.bookmarks.list.remove(&path);
            self.save_bookmarks();
            self.status = Some(format!("已移除書籤：{}", removed.display_title()));
            return Task::none();
        }
        loaded
            .page
            .measure()
            .collect()
            .map(move |layouts| bookmark(BookmarkMessage::Measured(id, layouts.into_iter().next())))
    }

    fn add_bookmark(&mut self, id: TabId, layout: Option<&PageLayout>) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        let Some(loaded) = tab.content.loaded() else {
            return;
        };
        let top = layout
            .and_then(PageLayout::top_block)
            .map_or(0, |(block, _)| block);
        let added = Bookmark::capture(tab.path().to_path_buf(), &loaded.document, top, now());
        let name = match &added.section {
            Some(section) => format!("{} › {section}", added.display_title()),
            None => added.display_title(),
        };
        self.bookmarks.missing.remove(&added.path);
        self.bookmarks.list.add(added);
        self.save_bookmarks();
        self.status = Some(format!("已加入書籤：{name}"));
    }

    fn show_pane(&mut self, pane: Pane) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.is_bookmarks()) {
            tab.content = super::tab::Content::Bookmarks(pane);
        }
        self.bookmarks.confirm_clear = false;
        self.bookmarks.check_missing();
    }

    fn remove_entry(&mut self, pane: Pane, path: &std::path::Path) {
        match pane {
            Pane::Bookmarks => {
                if self.bookmarks.list.remove(path) {
                    self.save_bookmarks();
                }
            }
            Pane::Visits => {
                if self.bookmarks.visits.remove(path) {
                    self.save_visits();
                }
            }
        }
    }

    fn remove_missing(&mut self, pane: Pane) {
        let missing: Vec<PathBuf> = self.bookmarks.missing.iter().cloned().collect();
        for path in &missing {
            self.remove_entry(pane, path);
        }
    }

    pub(in crate::browser) fn relocate_bookmarks(
        &mut self,
        from: &std::path::Path,
        to: &std::path::Path,
    ) {
        let bookmarks = &mut self.bookmarks;
        if let Some((_, noted)) = &mut bookmarks.noted
            && voile_core::watch::same_path(noted, from)
        {
            *noted = to.to_path_buf();
        }
        let listed = bookmarks.list.relocate(from, to);
        let visited = bookmarks.visits.relocate(from, to);
        if listed || visited {
            bookmarks.missing.remove(from);
            bookmarks.missing.remove(to);
        }
        if listed {
            self.save_bookmarks();
        }
        if visited {
            self.save_visits();
        }
    }
}

impl Bookmarks {
    fn check_missing(&mut self) {
        let paths = self
            .list
            .entries()
            .iter()
            .map(|bookmark| &bookmark.path)
            .chain(self.visits.entries().iter().map(|visit| &visit.path));
        self.missing = paths.filter(|path| !path.is_file()).cloned().collect();
    }
}
