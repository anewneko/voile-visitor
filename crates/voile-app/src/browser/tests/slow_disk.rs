use std::fs;
use std::time::Duration;

use voile_core::bookmarks::BookmarkStore;
use voile_core::disk::SlowDisk;

use super::follow::{click, move_outside};
use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use crate::browser::Message;
use crate::browser::bookmarks::Bookmarks;
use crate::browser::watching::Event;

const DELAY: Duration = Duration::from_millis(400);
const LIMIT: Duration = Duration::from_millis(200);

fn opened(files: &Files, text: &str) -> Harness {
    let path = files.write("a.md", text);
    Harness::with_stores(
        &[path],
        &files.path("config/drafts"),
        Some(&files.path("config/session.json")),
    )
}

fn stays_responsive(harness: &mut Harness, message: Message) {
    harness.longest = Duration::ZERO;
    harness.send(message);
    assert!(
        harness.longest < LIMIT,
        "update 被擋住 {:?}",
        harness.longest
    );
}

#[test]
fn saving_does_not_block() {
    let files = Files::new();
    let mut harness = opened(&files, "原文\n");
    harness.type_at_start(0, "改");
    let slow = SlowDisk::delaying(&files.path(""), DELAY);
    stays_responsive(&mut harness, Message::Save);
    drop(slow);
    assert_eq!(fs::read_to_string(files.path("a.md")).unwrap(), "改原文\n");
    assert!(!harness.active().is_modified());
}

#[test]
fn opening_does_not_block() {
    let files = Files::new();
    let b = files.write("b.md", "# 乙\n");
    let mut harness = opened(&files, "[乙](b.md)\n");
    let slow = SlowDisk::delaying(&files.path(""), DELAY);
    stays_responsive(&mut harness, Message::FilesChosen(vec![b.clone()]));
    assert_eq!(harness.active_path(), b);
    assert_eq!(harness.loaded().document.source(), "# 乙\n");
    stays_responsive(&mut harness, Message::Reload);
    stays_responsive(&mut harness, Message::CloseActiveTab);
    harness.browser.address = "b.md".to_owned();
    stays_responsive(&mut harness, Message::AddressSubmitted);
    assert_eq!(harness.active_path(), b);
    stays_responsive(&mut harness, Message::Back);
    drop(slow);
    assert_eq!(harness.active_path(), files.path("a.md"));
}

#[test]
fn leaving_a_page_with_unsaved_edits_does_not_block() {
    let files = Files::new();
    files.write("b.md", "# 乙\n");
    let mut harness = opened(&files, "[乙](b.md)\n");
    harness.browser.draft_pending = Some(std::time::Instant::now());
    harness.type_at_start(0, "改");
    assert!(harness.loaded().draft_dirty);
    let slow = SlowDisk::delaying(&files.path(""), DELAY);
    harness.longest = Duration::ZERO;
    click(&mut harness, "b.md");
    assert!(harness.longest < LIMIT, "{:?}", harness.longest);
    drop(slow);
    assert_eq!(harness.active_path(), files.path("b.md"));
    let draft = harness.store().load(&files.path("a.md")).unwrap().unwrap();
    assert_eq!(draft.text, "改[乙](b.md)\n");
}

#[test]
fn recording_visits_does_not_block() {
    let files = Files::new();
    let b = files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(&[]);
    harness.browser.bookmarks = Bookmarks::open(BookmarkStore::new(files.path("marks")));
    let slow = SlowDisk::delaying(&files.path("marks"), DELAY);
    stays_responsive(&mut harness, Message::FilesChosen(vec![b.clone()]));
    drop(slow);
    let written = Bookmarks::open(BookmarkStore::new(files.path("marks")));
    assert_eq!(written.visits.entries()[0].path, b);
}

#[test]
fn writing_drafts_and_the_session_does_not_block() {
    let files = Files::new();
    let mut harness = opened(&files, "原文\n");
    let slow = SlowDisk::delaying(&files.path("config"), DELAY);
    harness.longest = Duration::ZERO;
    harness.type_at_start(0, "改");
    assert!(harness.longest < LIMIT, "{:?}", harness.longest);
    drop(slow);
    let draft = harness.store().load(&files.path("a.md")).unwrap().unwrap();
    assert_eq!(draft.text, "改原文\n");
    assert!(files.path("config/session.json").is_file());
}

#[test]
fn looking_up_moves_does_not_block() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    let to = files.path("books/b.md");
    move_outside(&harness, &a, &to);
    let slow = SlowDisk::delaying(&files.path(""), DELAY);
    harness.longest = Duration::ZERO;
    index_changed(&mut harness);
    assert!(harness.longest < LIMIT, "{:?}", harness.longest);
    drop(slow);
    assert_eq!(harness.active_path(), to);
}

#[test]
fn reading_a_file_again_after_a_change_does_not_block() {
    let files = Files::new();
    let mut harness = opened(&files, "原文\n");
    let path = files.write("a.md", "外部修改\n");
    let slow = SlowDisk::delaying(&files.path(""), DELAY);
    stays_responsive(&mut harness, Message::Watch(Event::Changed(vec![path])));
    drop(slow);
    assert_eq!(harness.loaded().document.source(), "外部修改\n");
}
