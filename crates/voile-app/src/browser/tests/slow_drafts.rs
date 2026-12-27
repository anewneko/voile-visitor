use std::fs;
use std::path::{Path, PathBuf};

use voile_core::disk::SlowDisk;
use voile_core::draft::{self, ContentHash};
use voile_core::link::HistoryEntry;

use super::follow::move_outside;
use super::harness::{Files, Harness};
use super::links::in_library;
use crate::browser::drafting::Stored;
use crate::browser::watching::Event;
use crate::browser::{Go, Message};
use crate::i18n::Phrase;
use crate::i18n::saving::Draft;

struct Drafting {
    files: Files,
    path: PathBuf,
    harness: Harness,
    disk: SlowDisk,
}

impl Drafting {
    fn ready() -> Self {
        let files = Files::new();
        let path = files.write("a.md", "原文\n");
        let mut harness =
            Harness::with_drafts(std::slice::from_ref(&path), &files.path("config/drafts"));
        let disk = SlowDisk::held(&files.path(""));
        harness.hold();
        Self {
            files,
            path,
            harness,
            disk,
        }
    }

    fn type_and_pause(&mut self, text: &str) {
        self.harness.type_at_start(0, text);
        self.harness.send(Message::DraftDue);
        assert_eq!(self.harness.browser.draft_pending, None);
    }

    fn writing(&self) -> Option<u64> {
        let writing = self.harness.loaded().draft_writing.as_ref();
        writing.map(|writing| writing.ticket)
    }

    fn fail_the_write(&mut self, error: Phrase) -> u64 {
        let id = self.harness.active().id;
        let ticket = self.writing().unwrap();
        let failed = Stored::Draft(id, ticket, Err(error));
        self.harness.send(Message::Stored(failed));
        ticket
    }

    fn finish(&mut self) {
        self.disk.release();
        self.harness.finish();
        assert!(!self.harness.browser.is_storing());
    }

    fn draft_at(&self, path: &Path) -> Option<draft::Draft> {
        self.harness.store().load(path).unwrap()
    }

    fn assert_draft(&self, text: &str, base: &str) {
        let draft = self.draft_at(&self.path).unwrap();
        assert_eq!(draft.text, text);
        assert_eq!(draft.base, ContentHash::of(base));
    }
}

#[test]
fn edits_made_while_a_draft_is_written_reach_the_draft_too() {
    let mut drafting = Drafting::ready();
    drafting.type_and_pause("一");
    drafting.type_and_pause("二");
    drafting.finish();
    drafting.assert_draft("二一原文\n", "原文\n");
}

#[test]
fn a_draft_queued_behind_a_save_ends_up_with_the_saved_base() {
    let mut drafting = Drafting::ready();
    drafting.harness.type_at_start(0, "一");
    drafting.harness.send(Message::Save);
    drafting.type_and_pause("二");
    drafting.finish();
    assert_eq!(fs::read_to_string(&drafting.path).unwrap(), "一原文\n");
    drafting.assert_draft("二一原文\n", "一原文\n");
}

#[test]
fn saving_one_tab_keeps_the_draft_another_tab_is_writing() {
    let mut drafting = Drafting::ready();
    drafting.disk.release();
    drafting.harness.finish();
    let first = drafting.harness.active().id;
    let entry = HistoryEntry::new(drafting.path.clone(), None);
    let second = drafting.harness.browser.insert_tab(entry);
    let opened = drafting.harness.browser.take_deferred();
    drafting.harness.drive(opened);
    drafting.disk = SlowDisk::held(&drafting.files.path(""));
    drafting.harness.hold();
    drafting.harness.send(Message::Go(Go::Activate(first)));
    drafting.harness.type_at_start(0, "一");
    drafting.harness.send(Message::Save);
    drafting.harness.send(Message::Go(Go::Activate(second)));
    drafting.type_and_pause("乙");
    drafting.finish();
    assert_eq!(fs::read_to_string(&drafting.path).unwrap(), "一原文\n");
    assert_eq!(drafting.draft_at(&drafting.path).unwrap().text, "乙原文\n");
}

#[test]
fn a_failed_write_tries_the_newer_edits_once_and_then_stops() {
    let mut drafting = Drafting::ready();
    drafting.type_and_pause("一");
    drafting.type_and_pause("二");
    let error = || Phrase::from(Draft::NoFolder);
    let first = drafting.fail_the_write(error());
    assert_eq!(drafting.harness.browser.status, None);
    let second = drafting.writing();
    assert!(second.is_some() && second != Some(first));
    drafting.fail_the_write(error());
    assert_eq!(drafting.harness.browser.status, Some(error()));
    assert_eq!(drafting.writing(), None);
    assert!(drafting.harness.loaded().draft_dirty);
    drafting.finish();
    drafting.assert_draft("二一原文\n", "原文\n");
}

#[test]
fn leaving_with_a_draft_that_keeps_failing_gives_up() {
    let mut drafting = Drafting::ready();
    let next = drafting.files.path("b.md");
    drafting.type_and_pause("一");
    drafting.harness.type_at_start(0, "二");
    let go = Go::Push(HistoryEntry::new(next, None));
    drafting.harness.send(Message::Go(go));
    for _ in 0..2 {
        assert_eq!(drafting.harness.browser.waiting.len(), 1);
        drafting.fail_the_write(Draft::NoFolder.into());
    }
    assert_eq!(drafting.harness.browser.waiting.len(), 0);
    assert_eq!(drafting.writing(), None);
    drafting.finish();
    assert_eq!(drafting.harness.active_path(), drafting.path);
}

#[test]
fn a_document_moved_while_its_draft_is_written_takes_the_draft_along() {
    let files = Files::new();
    let from = files.write("books/a.md", "原文\n");
    let to = files.path("books/b.md");
    let mut harness = in_library(&files, std::slice::from_ref(&from));
    let disk = SlowDisk::held(harness.store().dir());
    harness.hold();
    harness.type_at_start(0, "一");
    harness.send(Message::DraftDue);
    move_outside(&harness, &from, &to);
    let event = Event::Changed(vec![from.clone()]);
    harness.send(Message::Watch(event));
    disk.release();
    harness.held.as_mut().unwrap().reverse();
    harness.finish();
    assert_eq!(harness.active_path(), to);
    let draft = harness.store().load(&to).unwrap().unwrap();
    assert_eq!(draft.text, "一原文\n");
    assert_eq!(harness.store().load(&from).unwrap(), None);
}
