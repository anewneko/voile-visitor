use std::fs;
use std::path::PathBuf;

use voile_core::link::HistoryEntry;
use voile_core::watch::same_path;

use super::harness::{Files, Harness, long_document};
use super::links::in_library;
use super::split::{ids, select_all, shown, split, split_open};
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::split::{HELD_BY_TWIN, SplitMessage};
use crate::browser::tab::TabId;
use crate::browser::tagging::TagMessage;
use crate::browser::watching::Event;
use crate::render;

fn top(harness: &mut Harness, id: TabId) -> usize {
    harness.layout_of(id).top_block().unwrap().0
}

fn place_both(harness: &mut Harness, left: usize, right: usize) {
    harness.scroll_to(right);
    harness.send(split(SplitMessage::Switch));
    harness.scroll_to(left);
    harness.send(split(SplitMessage::Switch));
}

fn opened_twice(path: PathBuf) -> Harness {
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let _ = harness.browser.insert_tab(HistoryEntry::new(path, None));
    harness
}

fn twins(files: &Files) -> (Harness, TabId, TabId) {
    let path = files.write("a.md", &long_document("甲", &["一", "二"]));
    let mut harness = opened_twice(path);
    harness.send(split(SplitMessage::Toggle));
    let [left, right] = shown(&harness).unwrap();
    (harness, left, right)
}

fn source(harness: &Harness, id: TabId) -> String {
    harness.loaded_of(id).document.source().to_owned()
}

#[test]
fn an_external_change_on_either_side_keeps_both_places() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    place_both(&mut harness, 12, 30);
    for (name, id) in [("a.md", left), ("b.md", right)] {
        let updated = format!("加在最前面\n\n{}", source(&harness, id));
        let path = files.write(name, &updated);
        harness.send(Message::Watch(Event::Changed(vec![path])));
        assert_eq!(source(&harness, id), updated);
    }
    assert_eq!(top(&mut harness, left), 13);
    assert_eq!(top(&mut harness, right), 31);
}

#[test]
fn a_missing_picture_arriving_keeps_both_places() {
    let files = Files::new();
    let text = |name: &str| {
        format!(
            "![圖](沒有.png)\n\n{}",
            long_document(name, &["甲節", "乙節"])
        )
    };
    let a = files.write("a.md", &text("a"));
    let b = files.write("b.md", &text("b"));
    let mut harness = Harness::new(&[a, b]);
    harness.send(split(SplitMessage::Toggle));
    let [left, right] = shown(&harness).unwrap();
    place_both(&mut harness, 12, 30);
    let picture = files.path("沒有.png");
    fs::write(&picture, b"not a picture").unwrap();
    harness.send(Message::Images(
        crate::browser::imaging::ImageMessage::Changed(vec![picture]),
    ));
    assert_eq!(top(&mut harness, left), 12);
    assert_eq!(top(&mut harness, right), 30);
}

#[test]
fn both_sides_get_their_backlinks_and_broken_links() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[乙](b.md) [無](x.md)\n");
    let b = files.write("books/b.md", "# 乙\n\n[甲](a.md) [無](y.md)\n");
    let mut harness = in_library(&files, &[a, b]);
    harness.send(split(SplitMessage::Toggle));
    let [left, right] = shown(&harness).unwrap();
    for (id, broken) in [(left, "x.md"), (right, "y.md")] {
        assert!(harness.browser.shown_backlinks(id).is_some());
        assert!(harness.loaded_of(id).page.broken().contains(broken));
    }
    let serials = |harness: &Harness| {
        [left, right].map(|id| harness.browser.shown_backlinks(id).unwrap().serial)
    };
    let before = serials(&harness);
    harness.send(split(SplitMessage::Switch));
    harness.send(split(SplitMessage::Switch));
    assert_eq!(serials(&harness), before, "換焦點不重新檢查");
}

#[test]
fn both_documents_enter_the_reading_history_once() {
    let files = Files::new();
    let (mut harness, _, _) = split_open(&files, &["a.md", "b.md"]);
    harness.send(split(SplitMessage::Switch));
    harness.send(split(SplitMessage::Switch));
    let visits = harness.browser.bookmarks.visits.entries();
    assert_eq!(visits.len(), 2);
    assert!(same_path(&visits[0].path, &files.path("b.md")));
}

#[test]
fn searching_one_side_leaves_the_other_alone() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    select_all(&mut harness, left);
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("後記".to_owned())));
    assert!(harness.browser.tab(right).unwrap().find.open);
    assert!(!harness.browser.tab(left).unwrap().find.open);
    assert!(harness.loaded_of(right).page.marked_terms().is_some());
    assert!(harness.loaded_of(left).page.marked_terms().is_none());
    assert!(harness.loaded_of(left).page.has_selection());

    harness.send(split(SplitMessage::Switch));
    harness.send(Message::Escape);
    assert!(harness.browser.tab(right).unwrap().find.open);
    assert!(!harness.loaded_of(left).page.has_selection());
}

#[test]
fn locking_and_tag_typing_are_per_side() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    harness.send(Message::ToggleLock);
    let typed = Message::Tagging(TagMessage::Input("設計".to_owned()));
    harness.send(Message::On(left, Box::new(typed)));
    let tab = |id| harness.browser.tab(id).unwrap();
    assert!(tab(right).locked && !tab(left).locked);
    assert_eq!(tab(left).tag_input, "設計");
    assert_eq!(tab(right).tag_input, "");
}

#[test]
fn unsaved_edits_hold_the_same_file_on_the_other_side_until_saved() {
    let files = Files::new();
    let (mut harness, left, right) = twins(&files);
    place_both(&mut harness, 12, 30);
    let original = source(&harness, left);
    harness.type_at_start(1, "改");
    assert!(harness.browser.tab(right).unwrap().is_modified());

    harness.send(split(SplitMessage::Switch));
    harness.scroll_to(12);
    harness.type_at_start(1, "擋");
    assert_eq!(source(&harness, left), original);
    assert!(!harness.loaded_of(left).editor.is_editing());
    assert_eq!(harness.status(), HELD_BY_TWIN);

    harness.send(split(SplitMessage::Switch));
    harness.send(Message::Save);
    assert!(
        harness.status().starts_with("已存檔"),
        "{}",
        harness.status()
    );
    assert_eq!(source(&harness, left), source(&harness, right));
    assert_eq!(top(&mut harness, left), 12);

    harness.send(split(SplitMessage::Switch));
    harness.type_at_start(1, "行");
    assert!(source(&harness, left).contains("行改"));
}

#[test]
fn undoing_every_edit_frees_the_other_side_too() {
    let files = Files::new();
    let (mut harness, left, _) = twins(&files);
    harness.type_at_start(1, "改");
    harness.send(Message::Editor(crate::editor::Message::Undo));
    harness.send(split(SplitMessage::Switch));
    harness.type_at_start(1, "行");
    assert!(source(&harness, left).contains('行'));
}

#[test]
fn a_checkbox_on_the_held_side_is_refused() {
    let files = Files::new();
    let path = files.write("a.md", "- [ ] 甲\n\n段落\n");
    let mut harness = opened_twice(path);
    harness.send(split(SplitMessage::Toggle));
    let [left, _] = shown(&harness).unwrap();
    harness.type_at_start(1, "改");
    let toggle = Message::Page(render::Message::ToggleTask { block: 0, at: 3 });
    harness.send(Message::On(left, Box::new(toggle)));
    assert_eq!(source(&harness, left), "- [ ] 甲\n\n段落\n");
    assert_eq!(harness.status(), HELD_BY_TWIN);
}

#[test]
fn without_a_split_two_tabs_of_a_file_edit_as_before() {
    let files = Files::new();
    let path = files.write("a.md", "甲\n");
    let mut harness = opened_twice(path);
    harness.type_at_start(0, "一");
    let second = ids(&harness)[1];
    harness.send(Message::TabPressed(second));
    harness.type_at_start(0, "二");
    assert_eq!(harness.loaded().document.source(), "二甲\n");
}
