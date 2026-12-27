use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use voile_core::disk::SlowDisk;
use voile_core::draft::ContentHash;
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness, set_aside};
use super::links::in_library;
use super::split::{shown, split};
use super::tagging::add;
use crate::browser::split::SplitMessage;
use crate::browser::watching::Event;
use crate::browser::{Go, Message};
use crate::conflict::{Choice, Prompt};

pub(super) struct Saving {
    files: Files,
    path: PathBuf,
    pub(super) harness: Harness,
    disk: SlowDisk,
}

impl Saving {
    pub(super) fn started() -> Self {
        let files = Files::new();
        let path = files.write("a.md", "原文\n");
        files.write("b.md", "# 乙\n");
        let mut harness =
            Harness::with_drafts(std::slice::from_ref(&path), &files.path("config/drafts"));
        harness.type_at_start(0, "一");
        let disk = SlowDisk::held(&files.path(""));
        harness.hold();
        harness.send(Message::Save);
        assert!(harness.active().is_modified());
        Self {
            files,
            path,
            harness,
            disk,
        }
    }

    pub(super) fn finish(&mut self) {
        self.disk.release();
        self.harness.finish();
    }

    pub(super) fn on_disk(&self) -> String {
        fs::read_to_string(&self.path).unwrap()
    }

    pub(super) fn draft(&self) -> Option<String> {
        let draft = self.harness.store().load(&self.path).unwrap();
        draft.map(|draft| draft.text)
    }

    pub(super) fn change_outside(&self, text: &str) {
        fs::write(&self.path, text).unwrap();
    }

    fn event(&mut self) {
        let event = Event::Changed(vec![self.path.clone()]);
        self.harness.send(Message::Watch(event));
    }

    fn deliver_in_reverse(&mut self) {
        self.harness.held.as_mut().unwrap().reverse();
        self.finish();
    }

    fn wait_for_the_write(&self) {
        self.disk.release();
        while self.harness.browser.disk.is_writing() {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn edits_made_while_saving_stay_unsaved_and_keep_their_draft() {
    let mut saving = Saving::started();
    saving.harness.type_at_start(0, "二");
    saving.finish();
    assert_eq!(saving.on_disk(), "一原文\n");
    assert_eq!(saving.harness.loaded().document.source(), "二一原文\n");
    assert!(saving.harness.active().is_modified());
    assert_eq!(saving.harness.prompt(), None);
    let draft = saving.harness.store().load(&saving.path).unwrap().unwrap();
    assert_eq!(draft.text, "二一原文\n");
    assert_eq!(draft.base, ContentHash::of("一原文\n"));
    saving.harness.send(Message::Save);
    assert_eq!(saving.on_disk(), "二一原文\n");
    assert!(!saving.harness.active().is_modified());
    assert_eq!(saving.draft(), None);
}

#[test]
fn saving_again_before_the_first_save_ends_writes_the_newest_text_last() {
    let mut saving = Saving::started();
    for text in ["二", "三"] {
        saving.harness.type_at_start(0, text);
        saving.harness.send(Message::Save);
    }
    saving.harness.send(Message::Save);
    saving.finish();
    assert_eq!(saving.on_disk(), "三二一原文\n");
    assert!(!saving.harness.active().is_modified());
    assert_eq!(saving.harness.prompt(), None);
    assert_eq!(saving.draft(), None);
}

#[test]
fn returning_to_the_old_text_while_saving_still_counts_as_an_edit() {
    let mut saving = Saving::started();
    let undo = Message::Editor(crate::editor::Message::Undo);
    saving.harness.send(undo);
    assert_eq!(saving.harness.loaded().document.source(), "原文\n");
    assert!(saving.harness.active().is_modified());
    saving.harness.send(Message::Save);
    saving.finish();
    assert_eq!(saving.on_disk(), "原文\n");
    assert!(!saving.harness.active().is_modified());
}

#[test]
fn tagging_while_saving_is_written_after_the_first_save() {
    let files = Files::new();
    let path = files.write("books/a.md", "原文\n");
    let mut harness = in_library(&files, std::slice::from_ref(&path));
    harness.type_at_start(0, "一");
    harness.send(Message::Escape);
    let disk = SlowDisk::held(&path);
    harness.hold();
    harness.send(Message::Save);
    add(&mut harness, "新標籤");
    disk.release();
    harness.finish();
    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("新標籤"), "{written}");
    assert!(written.ends_with("一原文\n"), "{written}");
    assert!(!harness.active().is_modified());
    assert_eq!(harness.prompt(), None);
}

#[test]
fn a_change_made_outside_before_the_save_still_asks() {
    let mut saving = Saving::started();
    saving.change_outside("AI 改過\n");
    saving.harness.type_at_start(0, "二");
    saving.finish();
    let conflict = Some(Prompt::SaveConflict { closing: false });
    assert_eq!(saving.harness.prompt(), conflict);
    assert_eq!(saving.on_disk(), "AI 改過\n");
    assert_eq!(saving.draft().as_deref(), Some("二一原文\n"));
    saving.harness.choose(Choice::KeepMine);
    assert_eq!(saving.on_disk(), "二一原文\n");
}

#[test]
fn a_file_deleted_before_the_save_still_asks() {
    let mut saving = Saving::started();
    fs::remove_file(&saving.path).unwrap();
    saving.finish();
    let missing = Some(Prompt::SaveMissing { closing: false });
    assert_eq!(saving.harness.prompt(), missing);
    assert!(!saving.path.exists());
}

fn set_readonly(path: &Path, readonly: bool) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(readonly);
    fs::set_permissions(path, permissions).unwrap();
}

#[test]
#[cfg(windows)]
fn saving_and_closing_keeps_the_tab_when_the_write_fails() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "一");
    set_readonly(&path, true);
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::Save);
    set_readonly(&path, false);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert!(harness.active().is_modified());
    assert!(!harness.active().is_saving());
    let status = harness.status();
    assert!(status.contains("無法寫入"), "{status}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "原文\n");
    assert!(harness.store().load(&path).unwrap().is_some());
}

#[test]
fn saving_and_closing_waits_for_the_write() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "一");
    harness.send(Message::CloseActiveTab);
    let disk = SlowDisk::held(&path);
    harness.hold();
    harness.choose(Choice::Save);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(fs::read_to_string(&path).unwrap(), "原文\n");
    disk.release();
    harness.finish();
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "一原文\n");
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn closing_while_saving_waits_and_a_conflict_keeps_the_tab() {
    for conflict in [false, true] {
        let mut saving = Saving::started();
        if conflict {
            saving.change_outside("AI 改過\n");
        }
        saving.harness.send(Message::CloseActiveTab);
        assert_eq!(saving.harness.browser.tabs.len(), 1);
        assert_eq!(saving.harness.prompt(), None);
        saving.finish();
        assert_eq!(saving.harness.browser.tabs.len(), usize::from(conflict));
        if conflict {
            let asked = Some(Prompt::SaveConflict { closing: false });
            assert_eq!(saving.harness.prompt(), asked);
        } else {
            assert_eq!(saving.on_disk(), "一原文\n");
        }
    }
}

#[test]
fn closing_with_edits_newer_than_the_save_asks() {
    let mut saving = Saving::started();
    saving.harness.type_at_start(0, "二");
    saving.harness.send(Message::CloseActiveTab);
    assert_eq!(saving.harness.prompt(), Some(Prompt::Close));
    saving.finish();
    assert_eq!(saving.harness.prompt(), Some(Prompt::Close));
    assert_eq!(saving.on_disk(), "一原文\n");
    saving.harness.choose(Choice::KeepDraft);
    assert!(saving.harness.browser.tabs.is_empty());
    assert_eq!(saving.draft().as_deref(), Some("二一原文\n"));
}

#[test]
fn leaving_while_saving_waits_and_a_conflict_stays_on_the_page() {
    for conflict in [false, true] {
        let mut saving = Saving::started();
        if conflict {
            saving.change_outside("AI 改過\n");
        }
        let b = saving.files.path("b.md");
        let go = Go::Push(HistoryEntry::new(b.clone(), None));
        saving.harness.send(Message::Go(go));
        assert_eq!(saving.harness.active_path(), saving.path);
        saving.finish();
        let expected = if conflict { saving.path.clone() } else { b };
        assert_eq!(saving.harness.active_path(), expected);
        assert_eq!(saving.draft().is_some(), conflict);
    }
}

#[test]
fn an_event_between_the_write_and_its_result_is_not_an_outside_change() {
    for edited in [false, true] {
        let mut saving = Saving::started();
        saving.wait_for_the_write();
        assert_eq!(saving.on_disk(), "一原文\n");
        assert_eq!(saving.harness.loaded().base, ContentHash::of("原文\n"));
        if edited {
            saving.harness.type_at_start(0, "二");
        }
        saving.event();
        saving.deliver_in_reverse();
        assert_eq!(saving.harness.prompt(), None);
        assert_eq!(saving.harness.active().is_modified(), edited);
        let status = saving.harness.status();
        assert!(status.starts_with("已儲存"), "{status}");
        let expected = if edited {
            "二一原文\n"
        } else {
            "一原文\n"
        };
        assert_eq!(saving.harness.loaded().document.source(), expected);
    }
}

#[test]
fn a_change_made_outside_right_after_the_save_is_noticed() {
    let mut saving = Saving::started();
    saving.wait_for_the_write();
    saving.change_outside("AI 改過\n");
    saving.event();
    saving.deliver_in_reverse();
    assert_eq!(saving.harness.loaded().document.source(), "AI 改過\n");
    assert!(!saving.harness.active().is_modified());
}

#[test]
fn the_other_half_follows_a_slow_save() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let entry = HistoryEntry::new(path.clone(), None);
    let _ = harness.browser.insert_tab(entry);
    let opened = harness.browser.take_deferred();
    harness.drive(opened);
    harness.send(split(SplitMessage::Toggle));
    let halves = shown(&harness).unwrap();
    harness.type_at_start(0, "一");
    let disk = SlowDisk::held(&path);
    harness.hold();
    harness.send(Message::Save);
    disk.release();
    harness.finish();
    for id in halves {
        let loaded = harness.loaded_of(id);
        assert_eq!(loaded.document.source(), "一原文\n");
        assert_eq!(loaded.prompt, None);
    }
}

#[test]
fn a_file_that_vanishes_after_a_save_leaves_the_newer_edits_as_a_draft() {
    let mut saving = Saving::started();
    saving.finish();
    saving.harness.type_at_start(0, "二");
    set_aside(&saving.path).unwrap();
    saving.event();
    assert!(saving.harness.is_missing());
    assert_eq!(saving.draft().as_deref(), Some("二一原文\n"));
}
