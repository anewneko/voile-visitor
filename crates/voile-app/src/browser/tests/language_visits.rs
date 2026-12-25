use std::fs;
use std::sync::Arc;

use iced::Point;
use voile_core::bookmarks::{Bookmark, BookmarkStore, Visit, now};
use voile_core::document::Document;
use voile_core::language::Reason;
use voile_core::library::Access;
use voile_core::search::SearchResults;

use super::harness::{Files, Harness};
use super::language_errors::unusable;
use super::language_library::{denied, shelf};
use super::search::library_id;
use super::tree_menu::refresh;
use crate::browser::Message;
use crate::browser::bookmarks::{BookmarkMessage, Bookmarks, Pane};
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::outline::OutlineMessage;
use crate::browser::search::SearchMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::context::{TreeMenuMessage, TreeTarget};

pub(super) type Visitor<'a> = &'a mut dyn FnMut(&mut Harness, &str);

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

pub(super) fn visit_libraries(files: &Files, visit: Visitor<'_>) {
    let mut empty = Harness::new(&[]);
    empty.send(library(LibraryMessage::Open));
    visit(&mut empty, "library-empty");
    let mut harness = shelf(files, &[]);
    let id = library_id(&harness, "books");
    let status = |status| library(LibraryMessage::Worker(id.clone(), status));
    visit(&mut harness, "tree-opening");
    refresh(&mut harness);
    visit(&mut harness, "tree");
    for (name, target, y) in [
        ("tree-library-menu", TreeTarget::Shelf(id.clone()), 140.0),
        (
            "tree-folder-menu",
            TreeTarget::Folder(files.path("books/sub")),
            170.0,
        ),
        (
            "tree-document-menu",
            TreeTarget::Document(files.path("books/a.md")),
            200.0,
        ),
        ("tree-blank-menu", TreeTarget::Blank, 450.0),
    ] {
        let menu = |message| Message::Sidebar(SidebarMessage::Menu(message));
        harness.send(menu(TreeMenuMessage::Pointed(Point::new(90.0, y))));
        harness.send(menu(TreeMenuMessage::Open(target)));
        visit(&mut harness, name);
        harness.send(menu(TreeMenuMessage::Close));
    }
    harness.send(library(LibraryMessage::Open));
    let ready = Status::Ready {
        count: 3,
        archived: 1,
        rebuilt: true,
    };
    let unavailable = Status::Unavailable {
        error: unusable(&files.path("books")),
        count: 1,
    };
    for (name, next) in [
        ("library-scanning", Status::Scanning { done: 1, total: 2 }),
        ("library-unavailable", unavailable),
        ("library-failed", Status::Failed(denied())),
        ("library-ready", ready),
    ] {
        harness.send(status(next));
        visit(&mut harness, name);
    }
    for (access, name) in [
        (Access::ReadOnly, "library-read-only"),
        (Access::Hidden, "library-hidden"),
    ] {
        harness.send(library(LibraryMessage::SetAccess(id.clone(), access)));
        visit(&mut harness, name);
    }
    harness.send(library(LibraryMessage::Rescan(id.clone())));
    visit(&mut harness, "library-rescan");
    harness.send(library(LibraryMessage::AskRemove(id.clone())));
    visit(&mut harness, "library-remove");
    harness.send(library(LibraryMessage::Remove(id.clone())));
    visit(&mut harness, "library-removed");
    harness.send(library(LibraryMessage::SetAccess(id, Access::Hidden)));
    visit(&mut harness, "library-access-gone");
    let books = files.path("books");
    harness.send(library(LibraryMessage::Chosen(Some(books))));
    visit(&mut harness, "library-added");
}

pub(super) fn visit_outline(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files, &[]);
    fs::create_dir_all(files.path("books/empty")).unwrap();
    let send = |harness: &mut Harness, message| harness.send(Message::Outline(message));
    for (typed, name) in [("", "all"), ("one", "found"), ("none", "nothing")] {
        for archived in [false, true] {
            send(&mut harness, OutlineMessage::Open(files.path("books")));
            send(&mut harness, OutlineMessage::IncludeArchived(archived));
            send(&mut harness, OutlineMessage::Filter(typed.to_owned()));
            visit(&mut harness, &format!("outline-{name}-{archived}"));
        }
    }
    let empty = files.path("books/empty");
    send(&mut harness, OutlineMessage::Open(empty));
    visit(&mut harness, "outline-empty");
    send(&mut harness, OutlineMessage::Open(files.path("elsewhere")));
    visit(&mut harness, "outline-outside");
}

pub(super) fn visit_bookmarks(files: &Files, visit: Visitor<'_>) {
    let bookmark = Message::Bookmarks;
    let path = files.write("notes/a.md", "# One\n\ntwo\n");
    files.write("damaged/bookmarks.json", "{ broken");
    files.write("damaged/visits.json", "{ broken");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    for (pane, name) in [
        (Pane::Bookmarks, "bookmarks-empty"),
        (Pane::Visits, "visits-empty"),
    ] {
        harness.browser.bookmarks = Bookmarks::default();
        harness.send(bookmark(BookmarkMessage::Open(pane)));
        visit(&mut harness, name);
        harness.send(Message::CloseDialog);
    }
    let store = BookmarkStore::new(files.path("damaged"));
    harness.browser.bookmarks = Bookmarks::open(store);
    harness.send(bookmark(BookmarkMessage::Open(Pane::Bookmarks)));
    visit(&mut harness, "bookmarks-damaged");
    harness.send(Message::CloseDialog);
    for name in ["bookmarks-added", "bookmarks-removed"] {
        harness.send(bookmark(BookmarkMessage::Toggle));
        visit(&mut harness, name);
    }
    let document = Document::open(&path).unwrap();
    for (index, minutes) in [0, 1, 30, 90, 3000, 60_000, 1_200_000].iter().enumerate() {
        let at = now() - minutes * 60;
        let relative = format!("notes/{index}.md");
        let path = if index % 2 == 0 {
            files.write(&relative, "# One\n")
        } else {
            files.path(&relative)
        };
        let state = &mut harness.browser.bookmarks;
        state
            .list
            .add(Bookmark::capture(path.clone(), &document, 0, at));
        state.visits.record(Visit::new(path, &document, at));
    }
    for (pane, name) in [(Pane::Bookmarks, "bookmarks"), (Pane::Visits, "visits")] {
        harness.send(bookmark(BookmarkMessage::Open(pane)));
        for (typed, state) in [("", "all"), ("0.md", "found"), ("none", "nothing")] {
            harness.send(bookmark(BookmarkMessage::Filter(typed.to_owned())));
            visit(&mut harness, &format!("{name}-{state}"));
        }
        harness.send(bookmark(BookmarkMessage::Filter(String::new())));
    }
    harness.send(bookmark(BookmarkMessage::Clear));
    visit(&mut harness, "visits-clear");
    harness.send(bookmark(BookmarkMessage::ConfirmClear(true)));
    visit(&mut harness, "visits-cleared");
}

pub(super) fn visit_search(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files, &[]);
    fs::create_dir_all(files.path("more")).unwrap();
    let more = files.path("more");
    harness.send(library(LibraryMessage::Chosen(Some(more))));
    harness.browser.status = None;
    harness.send(Message::Search(SearchMessage::Show));
    visit(&mut harness, "search-help");
    harness.send(Message::Search(SearchMessage::IncludeArchived(true)));
    let task = harness.browser.start_search("two".to_owned());
    harness.drive(task);
    visit(&mut harness, "search-found");
    let task = harness.browser.search_by_tag("red".to_owned());
    harness.drive(task);
    visit(&mut harness, "search-tag");
    let entry = harness.browser.libraries.entries()[0].clone();
    let page = &mut harness.browser.searches.page;
    page.batch = crate::browser::batch::Batch::default();
    page.results = Some(Arc::new(SearchResults {
        total: 7,
        problems: vec![(entry, Reason::new(std::io::Error::other("denied")))],
        ..SearchResults::default()
    }));
    visit(&mut harness, "search-failed");
    harness.browser.searches.page.pending = Some(0);
    visit(&mut harness, "search-updating");
    harness.browser.searches.page.results = None;
    visit(&mut harness, "search-searching");
    harness.browser.searches.page.results = Some(Arc::default());
    visit(&mut harness, "search-no-tag");
    harness.browser.searches.page.text = "none".to_owned();
    visit(&mut harness, "search-nothing");
    let mut harness = Harness::new(&[]);
    let _ = harness.browser.start_search("two".to_owned());
    visit(&mut harness, "search-no-library");
}
