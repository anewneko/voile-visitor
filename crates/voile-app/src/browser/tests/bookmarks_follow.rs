use std::path::{Path, PathBuf};

use voile_core::bookmarks::BookmarkStore;
use voile_core::graph::move_document;
use voile_core::library::{Library, Registry};

use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use crate::browser::Message;
use crate::browser::bookmarks::{BookmarkMessage, Bookmarks, Pane};
use crate::browser::library::Libraries;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::browser::watching::Event;
use crate::conflict::Choice;

fn move_outside(harness: &Harness, from: &Path, to: &Path) {
    let registry = harness.browser.libraries.registry().unwrap().clone();
    move_document(&registry, from, to).unwrap();
}

fn bookmark_paths(harness: &Harness) -> Vec<PathBuf> {
    let list = &harness.browser.bookmarks.list;
    list.entries().iter().map(|b| b.path.clone()).collect()
}

fn visit_paths(harness: &Harness) -> Vec<PathBuf> {
    let visits = &harness.browser.bookmarks.visits;
    visits.entries().iter().map(|v| v.path.clone()).collect()
}

#[test]
fn bookmarks_and_visits_follow_a_move_made_elsewhere() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n## 小節\n");
    let b = files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    harness.send(Message::FilesChosen(vec![b.clone()]));
    let to = files.path("books/sub/新.md");
    move_outside(&harness, &a, &to);
    index_changed(&mut harness);
    assert_eq!(bookmark_paths(&harness), std::slice::from_ref(&to));
    assert_eq!(visit_paths(&harness), [b, to.clone()]);
    harness.send(Message::Bookmarks(BookmarkMessage::Open(Pane::Bookmarks)));
    assert!(harness.browser.bookmarks.missing.is_empty());
    harness.send(Message::Bookmarks(BookmarkMessage::Pick {
        pane: Pane::Bookmarks,
        path: to.clone(),
        background: false,
    }));
    assert_eq!(harness.active_path(), to);
}

#[test]
fn bookmarks_follow_an_open_document_moved_elsewhere() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    let to = files.path("books/乙.md");
    move_outside(&harness, &a, &to);
    harness.send(Message::Watch(Event::Changed(vec![a.clone()])));
    assert_eq!(harness.active_path(), to);
    assert_eq!(bookmark_paths(&harness), std::slice::from_ref(&to));
    assert_eq!(visit_paths(&harness), [to]);
}

#[test]
fn a_move_made_while_the_app_was_closed_is_followed_once_the_library_is_ready() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut registry = Registry::load(&files.path("config")).unwrap();
    let entry = registry.add(&files.path("books")).unwrap();
    Library::open(&entry, &registry.index_file(&entry))
        .unwrap()
        .scan(|_| {})
        .unwrap();
    let store = files.path("config");
    let mut first = Harness::new(std::slice::from_ref(&a));
    first.browser.bookmarks = Bookmarks::open(BookmarkStore::new(store.clone()));
    first.send(Message::Bookmarks(BookmarkMessage::Toggle));
    drop(first);
    let to = files.path("books/新/a.md");
    move_document(&registry, &a, &to).unwrap();
    let mut second = Harness::new(&[]);
    second.browser.bookmarks = Bookmarks::open(BookmarkStore::new(store.clone()));
    second.browser.libraries = Libraries::new(registry);
    assert_eq!(bookmark_paths(&second), [a]);
    index_changed(&mut second);
    assert_eq!(bookmark_paths(&second), std::slice::from_ref(&to));
    let reopened = Bookmarks::open(BookmarkStore::new(store));
    assert_eq!(reopened.list.entries()[0].path, to);
    assert_eq!(reopened.visits.entries()[0].path, to);
}

#[test]
fn bookmarks_follow_a_move_made_from_the_app() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    let to = files.path("books/sub/a.md");
    let tab = harness.active().id;
    harness.send(Message::Links(LinkMessage::Relocate(
        RelocateMessage::Chosen {
            tab,
            from: a.clone(),
            to: Some(to.clone()),
        },
    )));
    harness.choose(Choice::Move);
    assert_eq!(harness.active_path(), to);
    assert_eq!(bookmark_paths(&harness), std::slice::from_ref(&to));
    assert_eq!(visit_paths(&harness), [to]);
}
