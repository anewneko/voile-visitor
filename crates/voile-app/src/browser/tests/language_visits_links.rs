use std::collections::HashMap;
use std::sync::Arc;

use super::harness::{Files, Harness};
use super::language_library::denied;
use super::language_visits::Visitor;
use super::links::{in_library, index_changed};
use super::repair::{open_from_list, repair};
use crate::browser::Message;
use crate::browser::dialog::Dialog;
use crate::browser::library::LibraryMessage;
use crate::browser::links::{Checked, LinkMessage, RepairForm, RepairMessage, Stage};
use crate::i18n::common::Common;
use crate::i18n::links::Moving;
use crate::i18n::repair::{Busy, Outcome};
use crate::i18n::{Clauses, List, Phrase};

const LONG: &str = "a folder with a long name/another folder with a long name";

fn link(message: LinkMessage) -> Message {
    Message::Links(message)
}

pub(super) fn visit_backlinks(files: &Files, visit: Visitor<'_>) {
    let path = files.write("books/a.md", "# One\n\n[gone](none.md)\n");
    files.write("books/b.md", "[one](a.md)\n\n[again](a.md)\n");
    files.write(&format!("books/{LONG}/c.md"), "[one](/a.md)\n");
    let mut harness = in_library(files, &[path]);
    harness.browser.status = None;
    visit(&mut harness, "backlinks");
    for (serial, backlinks, name) in [
        (1000, Err(denied()), "backlinks-failed"),
        (1001, Ok(None), "backlinks-outside"),
    ] {
        let checked = Checked {
            serial,
            path: harness.active_path(),
            backlinks,
            broken: HashMap::new(),
        };
        let id = harness.active().id;
        harness.send(link(LinkMessage::Checked(id, Arc::new(checked))));
        visit(&mut harness, name);
    }
    let alone = files.path("books/b.md");
    harness.send(Message::FilesChosen(vec![alone]));
    harness.browser.status = None;
    visit(&mut harness, "backlinks-none");
}

pub(super) fn visit_broken(files: &Files, visit: Visitor<'_>) {
    files.write("books/a.md", "# One\n");
    let text = "[gone](gone.md) [part](a.md#none)\n";
    files.write("books/b.md", text);
    files.write(&format!("books/{LONG}/c.md"), "# Three\n\n[x](/gone.md)\n");
    let mut harness = in_library(files, &[]);
    harness.send(Message::Library(LibraryMessage::Open));
    visit(&mut harness, "broken-pending");
    let id = index_changed(&mut harness);
    harness.send(link(LinkMessage::ToggleBroken(id.clone())));
    visit(&mut harness, "broken-list");
    files.write("books/b.md", "none\n");
    files.write(&format!("books/{LONG}/c.md"), "none\n");
    index_changed(&mut harness);
    visit(&mut harness, "broken-none");
    let failed = LinkMessage::Listed(id, 1000, Arc::new(Err(denied())));
    harness.send(link(failed));
    visit(&mut harness, "broken-failed");
}

fn change(harness: &mut Harness, change: impl FnOnce(&mut RepairForm)) {
    match &mut harness.browser.dialog {
        Some(Dialog::Repair(form)) => change(form),
        other => panic!("修復彈窗應開著：{other:?}"),
    }
}

pub(super) fn visit_repair(files: &Files, visit: Visitor<'_>) {
    let paths = ["a", "b", "c"].map(|name| {
        let text = format!("# Notes {name}\n\n[x](old.md#part) [y](old.md)\n");
        files.write(&format!("books/{name}.md"), &text)
    });
    files.write("books/sub/old.md", "---\narchived: true\n---\n# Old\n");
    files.write("books/old2.md", "# New\n");
    let mut harness = in_library(files, &[paths[1].clone()]);
    harness.type_at_start(0, "mine");
    harness.send(Message::Escape);
    open_from_list(&mut harness, 0);
    visit(&mut harness, "repair-documents");
    change(&mut harness, |form| {
        form.options.as_mut().unwrap().omitted = 1;
    });
    for (busy, name) in [
        (Busy::Planning, "repair-planning"),
        (Busy::Repairing, "repair-running"),
        (Busy::Creating, "repair-creating"),
    ] {
        change(&mut harness, |form| form.busy = Some(busy));
        visit(&mut harness, name);
    }
    change(&mut harness, |form| form.busy = None);
    repair(&mut harness, RepairMessage::AskCreate);
    visit(&mut harness, "repair-create");
    repair(&mut harness, RepairMessage::Back);
    repair(&mut harness, RepairMessage::Pick(0));
    visit(&mut harness, "repair-confirm");
    repair(&mut harness, RepairMessage::Include(0, false));
    repair(&mut harness, RepairMessage::Run);
    visit(&mut harness, "repair-done");
    let unwritable = |count| Phrase::from(Outcome::Unwritable { count });
    let notes = [unwritable(1), unwritable(3), Outcome::Unchecked.into()].map(|reason| {
        let name = "a.md".to_owned();
        Common::Because { name, reason }.into()
    });
    change(&mut harness, |form| {
        form.stage = Stage::Finished {
            summary: Outcome::Repaired {
                documents: 1,
                links: 1,
            }
            .into(),
            notes: notes.to_vec(),
        };
    });
    visit(&mut harness, "repair-unwritable");
}

pub(super) fn visit_repair_headings(files: &Files, visit: Visitor<'_>) {
    let text = "# One\n\n## Setting up\n\n## Steps\n";
    files.write("books/a.md", text);
    files.write("books/b.md", "[x](a.md#setting-it-up)\n");
    files.write("books/c.md", "[y](a.md#zzzzzz)\n");
    files.write("books/d.md", "[z](very/far/nothing.md)\n");
    let mut harness = in_library(files, &[]);
    for (index, name) in [
        (0, "repair-headings"),
        (1, "repair-no-headings"),
        (2, "repair-no-documents"),
    ] {
        open_from_list(&mut harness, index);
        visit(&mut harness, name);
    }
    repair(&mut harness, RepairMessage::AskCreate);
    visit(&mut harness, "repair-create-folders");
    change(&mut harness, |form| {
        form.busy = Some(Busy::Listing);
        form.options = None;
        form.stage = Stage::Choosing;
    });
    visit(&mut harness, "repair-listing");
}

pub(super) fn visit_moving(files: &Files, visit: Visitor<'_>) {
    let path = files.write("books/a.md", "# One\n");
    let mut harness = in_library(files, &[path]);
    let skipped = Moving::Skipped {
        count: 1,
        names: List(vec![files.path("books/b.md").display().to_string()]),
    };
    let moved = Moving::DocumentMoved {
        name: "sub/c.md".to_owned(),
        documents: 1,
        links: 3,
    };
    let later = Common::IndexLater { error: denied() };
    let notices: [(Phrase, &str); 7] = [
        (
            Clauses(vec![moved.into(), skipped.into(), later.into()]).into(),
            "moving-skipped",
        ),
        (Moving::NotInLibrary.into(), "moving-outside"),
        (Moving::NoDocument.into(), "moving-no-document"),
        (Moving::NotLoaded.into(), "moving-not-loaded"),
        (Moving::PromptOpen.into(), "moving-prompt"),
        (Moving::Failed { error: denied() }.into(), "moving-failed"),
        (
            Moving::Followed {
                path: files.path("books/c.md").display().to_string(),
            }
            .into(),
            "moving-followed",
        ),
    ];
    for (notice, name) in notices {
        harness.browser.status = Some(notice);
        visit(&mut harness, name);
    }
}
