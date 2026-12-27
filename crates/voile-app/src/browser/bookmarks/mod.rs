mod dialog;
mod open;
mod store;
mod view;

#[cfg(test)]
pub(in crate::browser) use view::ago;

use std::collections::HashSet;
use std::path::PathBuf;

use iced::Task;
use voile_core::bookmarks::{Bookmark, BookmarkList, BookmarkStore, Visit, VisitLog, now};
use voile_core::document::Document;
use voile_core::link::find_anchor;

use super::tab::{Tab, TabId};
use super::{Browser, Message};
use crate::i18n::{Phrase, bookmarks as words};
use crate::render::PageLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pane {
    #[default]
    Bookmarks,
    Visits,
}

impl Pane {
    pub(crate) fn title(self) -> words::Title {
        match self {
            Self::Bookmarks => words::Title::Bookmarks,
            Self::Visits => words::Title::Visits,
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
    problem: Option<Phrase>,
    filter: String,
    pub(crate) missing: HashSet<PathBuf>,
    confirm_clear: bool,
    pub(super) noted: Vec<(TabId, PathBuf)>,
    pub(crate) pane: Pane,
    list_progress: Progress,
    visits_progress: Progress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Progress {
    #[default]
    Idle,
    Writing,
    Outdated,
}

fn bookmark(message: BookmarkMessage) -> Message {
    Message::Bookmarks(message)
}

impl Browser {
    pub(super) fn bookmarking(&mut self, message: BookmarkMessage) -> Task<Message> {
        match message {
            BookmarkMessage::Toggle => self
                .active
                .map_or_else(Task::none, |id| self.toggle_bookmark(id)),
            BookmarkMessage::Measured(id, layout) => {
                self.add_bookmark(id, layout.as_ref());
                Task::none()
            }
            BookmarkMessage::Open(pane) => self.open_bookmark_dialog(pane),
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
                    self.status = Some(words::Notice::VisitsCleared.into());
                }
                Task::none()
            }
        }
    }

    pub(super) fn track_reading(&mut self) {
        let mut noted = Vec::new();
        let mut visits = Vec::new();
        for tab in self.shown_tabs().into_iter().rev() {
            let Some(tab) = self.tab(tab) else {
                continue;
            };
            let Some(loaded) = tab.content.loaded() else {
                continue;
            };
            let reading = (tab.id, tab.path().to_path_buf());
            if !self.bookmarks.noted.contains(&reading) {
                visits.push(Visit::new(reading.1.clone(), &loaded.document, now()));
            }
            noted.push(reading);
        }
        self.bookmarks.noted = noted;
        if visits.is_empty() {
            return;
        }
        for visit in visits {
            self.bookmarks.visits.record(visit);
        }
        self.save_visits();
    }

    pub(in crate::browser) fn is_bookmarked(&self, tab: &Tab) -> Option<bool> {
        tab.content.loaded()?;
        Some(self.bookmarks.list.contains(tab.path()))
    }

    pub(in crate::browser) fn toggle_bookmark(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tab(id).filter(|tab| tab.is_document()) else {
            return Task::none();
        };
        let Some(loaded) = tab.content.loaded() else {
            self.status = Some(words::Notice::CannotAdd.into());
            return Task::none();
        };
        let path = tab.path().to_path_buf();
        if let Some(removed) = self.bookmarks.list.get(&path).cloned() {
            self.bookmarks.list.remove(&path);
            self.save_bookmarks();
            let name = removed.display_title();
            self.status = Some(words::Notice::Removed { name }.into());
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
            .map(|(block, _)| block)
            .or_else(|| resting_block(tab, &loaded.document))
            .unwrap_or(0);
        let added = Bookmark::capture(tab.path().to_path_buf(), &loaded.document, top, now());
        let name = match &added.section {
            Some(section) => format!("{} › {section}", added.display_title()),
            None => added.display_title(),
        };
        self.bookmarks.missing.remove(&added.path);
        self.bookmarks.list.add(added);
        self.save_bookmarks();
        self.status = Some(words::Notice::Added { name }.into());
    }

    fn show_pane(&mut self, pane: Pane) {
        self.bookmarks.pane = pane;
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
        for (_, noted) in &mut bookmarks.noted {
            if voile_core::watch::same_path(noted, from) {
                *noted = to.to_path_buf();
            }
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

fn resting_block(tab: &Tab, document: &Document) -> Option<usize> {
    let entry = tab.history.current();
    let position = entry.position.map(|position| position.block);
    position.or_else(|| find_anchor(document, entry.anchor.as_deref()?))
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
