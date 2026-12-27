use std::fs;

use voile_core::disk::SlowDisk;
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness};
use super::slow_saving::Saving;
use crate::browser::drafting::Stored;
use crate::browser::{Go, Message};
use crate::conflict::{Choice, Prompt};

#[test]
fn exiting_waits_for_every_write() {
    let mut saving = Saving::started();
    saving.harness.type_at_start(0, "二");
    let leaving = saving.harness.browser.saving(&Message::CloseRequested);
    let deferred = saving.harness.browser.take_deferred();
    assert!(saving.harness.browser.exiting);
    assert!(saving.harness.browser.is_storing());
    saving.finish();
    saving.harness.drive(leaving);
    saving.harness.drive(deferred);
    assert!(saving.harness.exited);
    assert!(!saving.harness.browser.is_storing());
    assert_eq!(saving.on_disk(), "一原文\n");
    assert_eq!(saving.draft().as_deref(), Some("二一原文\n"));
}

#[test]
fn nothing_exits_while_the_disk_is_held() {
    let mut saving = Saving::started();
    let leaving = saving.harness.browser.saving(&Message::CloseRequested);
    saving.harness.drive(leaving);
    assert!(!saving.harness.exited);
    saving.finish();
    assert!(saving.harness.exited);
    assert_eq!(saving.on_disk(), "一原文\n");
}

#[test]
fn exiting_is_called_off_when_the_save_conflicts() {
    let mut saving = Saving::started();
    saving.change_outside("AI 改過\n");
    let _ = saving.harness.browser.saving(&Message::CloseRequested);
    saving.finish();
    assert!(!saving.harness.exited);
    let asked = Some(Prompt::SaveConflict { closing: false });
    assert_eq!(saving.harness.prompt(), asked);
    saving.harness.send(Message::CloseRequested);
    assert!(saving.harness.exited);
    assert_eq!(saving.draft().as_deref(), Some("一原文\n"));
}

#[test]
fn a_draft_that_cannot_be_written_blocks_leaving_and_the_first_exit() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let blocked = files.write("drafts", "這是檔案，不是資料夾");
    let mut harness = Harness::with_drafts(std::slice::from_ref(&path), &blocked);
    harness.type_at_start(0, "一");
    let b = files.write("b.md", "# 乙\n");
    harness.send(Message::Go(Go::Push(HistoryEntry::new(b, None))));
    assert_eq!(harness.active_path(), path);
    assert_eq!(harness.loaded().document.source(), "一原文\n");
    assert!(harness.browser.waiting.is_empty());
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::KeepDraft);
    assert_eq!(harness.browser.tabs.len(), 1);
    harness.send(Message::CloseRequested);
    assert!(!harness.exited);
    assert!(harness.browser.exit_blocked);
    harness.send(Message::CloseRequested);
    assert!(harness.exited);
}

#[test]
fn a_page_still_loading_at_exit_is_what_the_next_start_shows() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let next = files.write("b.md", "# 乙\n");
    let (drafts, session) = (files.path("drafts"), files.path("session.json"));
    let mut harness = Harness::with_stores(&[path], &drafts, Some(&session));
    let disk = SlowDisk::held(&next);
    harness.hold();
    let entry = HistoryEntry::new(next.clone(), None);
    harness.send(Message::Go(Go::Push(entry)));
    let loading = harness.held.replace(Vec::new());
    harness.held = None;
    harness.send(Message::CloseRequested);
    assert!(harness.exited);
    disk.release();
    drop((loading, harness));
    let again = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(again.active_path(), next);
    assert_eq!(again.loaded().document.source(), "# 乙\n");
}

#[test]
fn a_late_list_of_drafts_does_not_bring_a_discarded_one_back() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "一");
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::KeepDraft);
    harness.browser.refresh_waiting_drafts();
    drop(harness.browser.take_deferred());
    let late = Stored::WaitingDrafts(harness.browser.drafts_listed, vec![path.clone()]);
    fs::remove_dir_all(harness.store().dir()).unwrap();
    harness.browser.refresh_waiting_drafts();
    let newest = harness.browser.take_deferred();
    harness.drive(newest);
    harness.send(Message::Stored(late));
    assert_eq!(
        harness.browser.waiting_drafts,
        Vec::<std::path::PathBuf>::new()
    );
}
