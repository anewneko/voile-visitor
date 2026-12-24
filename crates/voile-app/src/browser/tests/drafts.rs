use std::fs;

use voile_core::amend;
use voile_core::draft::{ContentHash, Draft};
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness};
use crate::browser::watching::Event;
use crate::browser::{Go, Message};
use crate::conflict::{Choice, Prompt};

#[test]
fn edits_survive_closing_the_app_and_are_listed_on_the_welcome_page() {
    let files = Files::new();
    let path = files.write("a.md", "# 標題\r\n\r\n段落\r\n");
    let drafts = files.path("drafts");
    let mut first = Harness::with_drafts(std::slice::from_ref(&path), &drafts);
    first.type_at_start(1, "未存的");
    first.send(Message::CloseRequested);
    drop(first);
    assert_eq!(fs::read_to_string(&path).unwrap(), "# 標題\r\n\r\n段落\r\n");

    let mut second = Harness::with_drafts(&[], &drafts);
    assert_eq!(second.browser.waiting_drafts, std::slice::from_ref(&path));
    second.send(Message::FilesChosen(vec![path.clone()]));
    assert_eq!(
        second.loaded().document.source(),
        "# 標題\r\n\r\n未存的段落\r\n"
    );
    assert!(second.active().is_modified());
    assert!(second.status().starts_with("已還原上次未存的變更"));
    assert_eq!(second.prompt(), None);
    second.send(Message::Save);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# 標題\r\n\r\n未存的段落\r\n"
    );
    assert_eq!(second.store().list().unwrap(), []);
}

#[test]
fn drafts_are_written_after_each_change_without_waiting_for_exit() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "一");
    let draft = harness.store().load(&path).unwrap().unwrap();
    assert_eq!(draft.text, "一段落\n");
    assert_eq!(draft.base, ContentHash::of("段落\n"));
    harness.type_at_start(0, "二");
    assert_eq!(
        harness.store().load(&path).unwrap().unwrap().text,
        "二一段落\n"
    );
}

#[test]
fn navigating_away_and_back_restores_the_edits() {
    let files = Files::new();
    let a = files.write("a.md", "[下一份](b.md)\n\n段落\n");
    let b = files.write("b.md", "# B\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.type_at_start(1, "改");
    harness.send(Message::Go(Go::Push(HistoryEntry::new(b.clone(), None))));
    assert_eq!(harness.active_path(), b);
    assert_eq!(
        harness.store().load(&a).unwrap().unwrap().text,
        "[下一份](b.md)\n\n改段落\n"
    );
    harness.send(Message::Go(Go::Back));
    assert_eq!(
        harness.loaded().document.source(),
        "[下一份](b.md)\n\n改段落\n"
    );
    assert!(harness.active().is_modified());
    harness.send(Message::Go(Go::Reload));
    assert_eq!(
        harness.loaded().document.source(),
        "[下一份](b.md)\n\n改段落\n"
    );
    assert!(harness.active().is_modified());
    assert_eq!(fs::read_to_string(&a).unwrap(), "[下一份](b.md)\n\n段落\n");
}

fn draft_for(harness: &Harness, path: &std::path::Path, base: &str, text: &str) {
    let draft = Draft::new(path.to_path_buf(), ContentHash::of(base), text.to_owned());
    harness.store().save(&draft).unwrap();
}

#[test]
fn a_draft_older_than_the_file_asks_and_stays_read_only() {
    let files = Files::new();
    let path = files.write("a.md", "AI 改過\n");
    let mut harness = Harness::new(&[]);
    draft_for(&harness, &path, "原文\n", "我的草稿\n");
    harness.send(Message::FilesChosen(vec![path.clone()]));
    assert_eq!(
        harness.prompt(),
        Some(Prompt::DraftConflict {
            draft: "我的草稿\n".to_owned()
        })
    );
    assert_eq!(harness.loaded().document.source(), "AI 改過\n");
    harness.type_at_start(0, "x");
    harness.send(Message::Escape);
    assert_eq!(harness.loaded().document.source(), "AI 改過\n");
    assert!(harness.prompt().is_some());

    harness.choose(Choice::UseDraft);
    assert_eq!(harness.prompt(), None);
    assert_eq!(harness.loaded().document.source(), "我的草稿\n");
    assert!(harness.active().is_modified());
    let stored = harness.store().load(&path).unwrap().unwrap();
    assert_eq!(stored.base, ContentHash::of("AI 改過\n"));
    harness.send(Message::Save);
    assert_eq!(harness.prompt(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), "我的草稿\n");
}

#[test]
fn taking_the_file_over_an_old_draft_deletes_the_draft() {
    let files = Files::new();
    let path = files.write("a.md", "AI 改過\n");
    let mut harness = Harness::new(&[]);
    draft_for(&harness, &path, "原文\n", "我的草稿\n");
    harness.send(Message::FilesChosen(vec![path.clone()]));
    harness.choose(Choice::TakeFile);
    assert_eq!(harness.prompt(), None);
    assert_eq!(harness.loaded().document.source(), "AI 改過\n");
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn a_draft_equal_to_the_file_is_deleted_silently() {
    let files = Files::new();
    let path = files.write("a.md", "相同\n");
    let mut harness = Harness::new(&[]);
    draft_for(&harness, &path, "原文\n", "相同\n");
    harness.send(Message::FilesChosen(vec![path.clone()]));
    assert_eq!(harness.prompt(), None);
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn closing_an_unanswered_draft_conflict_keeps_the_draft() {
    let files = Files::new();
    let path = files.write("a.md", "AI 改過\n");
    let mut harness = Harness::new(&[]);
    draft_for(&harness, &path, "原文\n", "我的草稿\n");
    harness.send(Message::FilesChosen(vec![path.clone()]));
    harness.send(Message::CloseActiveTab);
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(
        harness.store().load(&path).unwrap().unwrap().text,
        "我的草稿\n"
    );
}

#[test]
fn the_draft_timer_waits_for_the_delay_before_writing() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.browser.draft_delay = std::time::Duration::from_millis(30);
    let started = std::time::Instant::now();
    harness.type_at_start(0, "改");
    assert!(started.elapsed() >= std::time::Duration::from_millis(30));
    assert_eq!(harness.browser.draft_pending, None);
    assert_eq!(
        harness.store().load(&path).unwrap().unwrap().text,
        "改段落\n"
    );
}

fn edited_by_ai(path: &std::path::Path) -> String {
    let read = amend::read(path).unwrap();
    let text = amend::replace_text(&read.text, "第二段", "AI 改的").unwrap();
    amend::write(path, &text, read.stamp).unwrap();
    text
}

#[test]
fn an_edit_through_mcp_never_costs_the_unsaved_changes() {
    let files = Files::new();
    let original = "第一段 >!密碼!<\r\n\r\n第二段\r\n";
    let mine = "我的第一段 >!密碼!<\r\n\r\n第二段\r\n";
    let open = files.write("open.md", original);
    let closed = files.write("closed.md", original);
    let mut harness = Harness::new(std::slice::from_ref(&open));
    harness.type_at_start(0, "我的");
    let changed = edited_by_ai(&open);
    harness.send(Message::Watch(Event::Changed(vec![open.clone()])));
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    assert_eq!(harness.loaded().document.source(), mine);
    assert_eq!(fs::read_to_string(&open).unwrap(), changed);

    draft_for(&harness, &closed, original, mine);
    let changed = edited_by_ai(&closed);
    harness.send(Message::FilesChosen(vec![closed.clone()]));
    let draft = mine.to_owned();
    assert_eq!(harness.prompt(), Some(Prompt::DraftConflict { draft }));
    assert_eq!(harness.loaded().document.source(), changed);
    assert_eq!(fs::read_to_string(&closed).unwrap(), changed);
}
