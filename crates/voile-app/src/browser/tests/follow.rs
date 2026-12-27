use std::fs;
use std::path::{Path, PathBuf};

use voile_core::draft::ContentHash;
use voile_core::graph::move_document;
use voile_core::library::{Library, Registry};

use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use crate::browser::Message;
use crate::browser::library::Libraries;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::browser::watching::Event;
use crate::conflict::{Choice, Prompt};
use crate::render;

pub(super) fn click(harness: &mut Harness, target: &str) {
    harness.send(Message::Page(render::Message::LinkClicked(
        target.to_owned(),
    )));
}

pub(super) fn move_outside(harness: &Harness, from: &Path, to: &Path) {
    let registry = harness.browser.libraries.registry().unwrap().clone();
    move_document(&registry, from, to).unwrap();
}

fn vanished(harness: &mut Harness, path: &Path) {
    harness.send(Message::Watch(Event::Changed(vec![path.to_path_buf()])));
}

fn history(harness: &Harness, index: usize) -> Vec<PathBuf> {
    harness.browser.tabs[index]
        .history
        .entries()
        .iter()
        .map(|entry| entry.path.clone())
        .collect()
}

#[test]
fn an_open_document_moved_elsewhere_follows_to_its_new_path() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[乙](b.md)\n");
    let b = files.write("books/b.md", "# 乙\n\n[甲](a.md)\n");
    let mut harness = in_library(&files, std::slice::from_ref(&b));
    click(&mut harness, "a.md");
    click(&mut harness, "b.md");
    click(&mut harness, "a.md");
    let to = files.path("books/sub/新.md");
    move_outside(&harness, &a, &to);
    vanished(&mut harness, &a);
    assert_eq!(harness.active_path(), to);
    assert!(!harness.is_missing());
    let moved = "# 甲\n\n[乙](../b.md)\n";
    assert_eq!(harness.loaded().document.source(), moved);
    assert_eq!(harness.loaded().base, ContentHash::of(moved));
    assert!(!harness.active().is_modified());
    assert_eq!(harness.browser.address, to.display().to_string());
    assert!(
        harness.status().starts_with("文件已被移到"),
        "{}",
        harness.status()
    );
    assert_eq!(history(&harness, 0), [b.clone(), to.clone(), b, to]);
}

#[test]
fn unsaved_edits_follow_the_move_and_keep_their_draft() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n本文\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    harness.type_at_start(1, "我的");
    harness.send(Message::DraftDue);
    assert!(harness.store().load(&a).unwrap().is_some());
    let to = files.path("books/乙.md");
    move_outside(&harness, &a, &to);
    vanished(&mut harness, &a);
    assert_eq!(harness.active_path(), to);
    assert_eq!(harness.prompt(), None);
    assert!(harness.active().is_modified());
    assert_eq!(harness.loaded().document.source(), "# 甲\n\n我的本文\n");
    assert_eq!(harness.store().load(&a).unwrap(), None);
    let draft = harness.store().load(&to).unwrap().unwrap();
    assert_eq!(draft.text, "# 甲\n\n我的本文\n");
}

#[test]
fn unsaved_edits_ask_when_the_move_also_rewrote_the_file() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[乙](b.md)\n");
    files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    harness.type_at_start(0, "新");
    let to = files.path("books/sub/a.md");
    move_outside(&harness, &a, &to);
    vanished(&mut harness, &a);
    assert_eq!(harness.active_path(), to);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    assert!(harness.active().is_modified());
}

#[test]
fn a_document_replaced_by_other_content_is_not_followed() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    fs::write(&a, "# 外部改過\n").unwrap();
    let to = files.path("books/b.md");
    move_outside(&harness, &a, &to);
    vanished(&mut harness, &a);
    assert_eq!(harness.active_path(), a);
    assert!(harness.is_missing());
}

#[test]
fn pages_further_back_follow_once_the_library_catches_up() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[乙](b.md)\n");
    let b = files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    click(&mut harness, "b.md");
    let to = files.path("books/sub/a.md");
    move_outside(&harness, &a, &to);
    index_changed(&mut harness);
    assert_eq!(history(&harness, 0), [to.clone(), b]);
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), to);
    assert_eq!(
        harness.loaded().document.source(),
        "# 甲\n\n[乙](../b.md)\n"
    );
}

#[test]
fn moving_from_the_app_rewrites_back_and_forward_pages_in_every_tab() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[乙](b.md)\n");
    let b = files.write("books/b.md", "# 乙\n\n[甲](a.md)\n");
    let mut harness = in_library(&files, &[b.clone(), a.clone()]);
    harness.send(Message::CycleTab { forward: true });
    click(&mut harness, "b.md");
    click(&mut harness, "a.md");
    harness.send(Message::Back);
    assert_eq!(history(&harness, 1), [a.clone(), b.clone(), a.clone()]);
    harness.send(Message::CycleTab { forward: true });
    click(&mut harness, "a.md");
    assert_eq!(harness.active_path(), a);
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
    assert_eq!(history(&harness, 0), [b.clone(), to.clone()]);
    assert_eq!(history(&harness, 1), [to.clone(), b, to]);
}

fn with_session(files: &Files, paths: &[PathBuf]) -> Harness {
    let registry = Registry::load(&files.path("config")).unwrap();
    let mut harness = Harness::with_stores(
        paths,
        &files.path("config/drafts"),
        Some(&files.path("config/session.json")),
    );
    harness.browser.libraries = Libraries::new(registry);
    harness
}

fn register(files: &Files) -> Registry {
    let mut registry = Registry::load(&files.path("config")).unwrap();
    let entry = registry.add(&files.path("books")).unwrap();
    let mut library = Library::open(&entry, &registry.index_file(&entry)).unwrap();
    library.scan(|_| {}).unwrap();
    registry
}

#[test]
fn followed_paths_are_what_the_next_start_restores() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[乙](b.md)\n");
    let b = files.write("books/b.md", "# 乙\n");
    register(&files);
    let mut first = with_session(&files, std::slice::from_ref(&a));
    click(&mut first, "b.md");
    let to = files.path("books/sub/a.md");
    move_outside(&first, &a, &to);
    index_changed(&mut first);
    first.send(Message::CloseRequested);
    drop(first);
    let mut second = with_session(&files, &[]);
    assert_eq!(history(&second, 0), [to.clone(), b]);
    second.send(Message::Back);
    assert_eq!(second.active_path(), to);
    assert!(!second.is_missing());
}

#[test]
fn a_move_made_while_the_app_was_closed_is_followed_after_the_next_start() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let registry = register(&files);
    let mut first = with_session(&files, std::slice::from_ref(&a));
    first.send(Message::CloseRequested);
    drop(first);
    let to = files.path("books/新/a.md");
    move_document(&registry, &a, &to).unwrap();
    let mut second = with_session(&files, &[]);
    assert_eq!(second.active_path(), a);
    assert!(second.is_missing());
    index_changed(&mut second);
    assert_eq!(second.active_path(), to);
    assert_eq!(second.loaded().document.source(), "# 甲\n");
}
