use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use iced::widget::operation;
use voile_core::delete::{Contents, DeletePlan};
use voile_core::language::Reason;

use super::completion::press;
use super::harness::{Files, Harness};
use super::language_library::{denied, shelf};
use super::language_visits::Visitor;
use super::tag_picker;
use super::tagging::{add, tag};
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::delete::{DeleteForm, DeleteMessage};
use crate::browser::dialog::Dialog;
use crate::browser::find::FindMessage;
use crate::browser::library::LibraryMessage;
use crate::browser::mode::Mode;
use crate::browser::rename::{RenameForm, RenameMessage, Stage};
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::split::SplitMessage;
use crate::browser::tagging::TagMessage;
use crate::browser::{Browser, Message};
use crate::i18n::split::Split;

pub(super) fn visit_address(files: &Files, visit: Visitor<'_>) {
    let path = files.write("books/a.md", "# One\n\n## Two\n\n### Three\n");
    files.write("books/folder/b.md", "# Four\n");
    let complete = |harness: &mut Harness, typed: &str| {
        harness.drive(operation::focus(Browser::address_id()));
        harness.send(Message::AddressChanged(typed.to_owned()));
        press(harness, Named::Tab, Modifiers::empty());
    };
    let mut empty = Harness::new(&[]);
    complete(&mut empty, "#x");
    visit(&mut empty, "address-no-document");
    let mut harness = Harness::new(&[path]);
    for (typed, name) in [
        ("", "address-files"),
        ("#", "address-sections"),
        ("zzz", "address-no-files"),
        ("#zzz", "address-no-sections"),
        ("none\\a", "address-missing"),
    ] {
        complete(&mut harness, typed);
        visit(&mut harness, name);
    }
}

pub(super) fn visit_creating(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files, &[]);
    let ask = |kind| Message::Create(CreateMessage::Ask(kind, files.path("books")));
    for (kind, name) in [
        (NewKind::Document, "create-file"),
        (NewKind::Folder, "create-folder"),
    ] {
        harness.send(ask(kind));
        visit(&mut harness, name);
        harness.send(Message::CloseDialog);
    }
    let create = |message| Message::Create(message);
    let created = files.path("books/new.md");
    harness.send(create(CreateMessage::Chosen(Some(created.clone()))));
    visit(&mut harness, "create-done");
    let missing = files.path("books/none.md");
    harness.send(create(CreateMessage::Begin(missing.clone())));
    visit(&mut harness, "create-not-opened-because");
    harness.browser.status = None;
    harness.send(create(CreateMessage::Begin(missing)));
    visit(&mut harness, "create-not-opened");
    harness.send(Message::SetMode(Mode::Locked));
    harness.browser.status = None;
    harness.send(create(CreateMessage::Begin(created)));
    assert!(harness.status().contains("已鎖定編輯"));
    visit(&mut harness, "create-locked");
}

pub(super) fn visit_renaming(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files, &[]);
    let send = |harness: &mut Harness, message| harness.send(Message::Rename(message));
    let folder = TreeItem::Folder(files.path("books/sub"));
    send(&mut harness, RenameMessage::Ask(folder));
    visit(&mut harness, "rename-folder");
    harness.send(Message::CloseDialog);
    let document = TreeItem::Document(files.path("books/a.md"));
    send(&mut harness, RenameMessage::Ask(document));
    visit(&mut harness, "rename-file");
    send(&mut harness, RenameMessage::Submit);
    visit(&mut harness, "rename-same");
    send(&mut harness, RenameMessage::Name("z".to_owned()));
    std::fs::write(files.path("books/bad.md"), [0xff, 0xfe, 0x00]).unwrap();
    send(&mut harness, RenameMessage::Submit);
    visit(&mut harness, "rename-confirm");
    let asked = match &harness.browser.dialog {
        Some(Dialog::Rename(form)) => RenameForm::clone(form),
        other => panic!("應該開了重新命名的彈窗：{other:?}"),
    };
    for (stage, name) in [
        (Stage::Planning(PathBuf::new()), "rename-planning"),
        (Stage::Running, "rename-running"),
    ] {
        let form = RenameForm {
            stage,
            ..asked.clone()
        };
        harness.browser.dialog = Some(Dialog::Rename(form));
        visit(&mut harness, name);
    }
}

pub(super) fn visit_deleting(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files, &[]);
    let send = |harness: &mut Harness, message| harness.send(Message::Delete(message));
    let document = TreeItem::Document(files.path("books/a.md"));
    send(&mut harness, DeleteMessage::Ask(document));
    visit(&mut harness, "delete-file");
    let folder = TreeItem::Folder(files.path("books/sub"));
    let plan = |documents, others, incomplete, referrers| DeletePlan {
        path: files.path("books/sub"),
        contents: Some(Contents {
            documents,
            others,
            incomplete,
        }),
        referrers,
    };
    let unknown = || Err(Reason::new(io::Error::other("denied")));
    for (plan, problem, running, name) in [
        (None, None, false, "delete-planning"),
        (None, Some(denied()), false, "delete-failed"),
        (Some(plan(0, 0, false, Ok(0))), None, false, "delete-empty"),
        (Some(plan(3, 0, false, Ok(1))), None, true, "delete-running"),
        (Some(plan(3, 4, false, Ok(2))), None, false, "delete-folder"),
        (Some(plan(0, 0, true, Ok(0))), None, false, "delete-unread"),
        (Some(plan(1, 0, true, Ok(0))), None, false, "delete-partial"),
        (
            Some(plan(3, 4, true, unknown())),
            None,
            false,
            "delete-incomplete",
        ),
    ] {
        harness.browser.dialog = Some(Dialog::Delete(DeleteForm {
            item: folder.clone(),
            plan,
            problem,
            running,
        }));
        visit(&mut harness, name);
    }
    harness.send(Message::CloseDialog);
    for (result, name) in [
        (Ok(None), "delete-done"),
        (Ok(unknown().err()), "delete-index-later"),
        (Err(denied()), "delete-not-done"),
    ] {
        let done = DeleteMessage::Done(folder.clone(), Arc::new(result));
        send(&mut harness, done);
        visit(&mut harness, name);
    }
}

pub(super) fn visit_tags(files: &Files, visit: Visitor<'_>) {
    let empty = Files::new();
    let mut harness = shelf(&empty, &["books/a.md"]);
    harness.browser.tagging = crate::browser::tagging::Tagging::default();
    tag(&mut harness, TagMessage::Open);
    visit(&mut harness, "tags-empty");
    files.write("books/d.md", "---\ntags: [design, reading]\n---\n# D\n");
    let path = files.write("books/a.md", "# One\n\ntwo\n");
    let mut harness = super::search::with_libraries(files, &[path], &["books"]);
    let task = harness.browser.refresh_tags();
    harness.drive(task);
    add(&mut harness, "red blue");
    visit(&mut harness, "tags-bar");
    harness.browser.status = None;
    visit(&mut harness, "tags-tip");
    tag_picker::open(&mut harness);
    visit(&mut harness, "tags-picker");
    let typed = "one two, \"science fiction\"";
    tag(&mut harness, TagMessage::Input(typed.to_owned()));
    visit(&mut harness, "tags-typed");
    tag(&mut harness, TagMessage::Close);
    add(&mut harness, "red");
    visit(&mut harness, "tags-already");
    for name in ["tags-removed", "tags-not-there"] {
        tag(&mut harness, TagMessage::Remove("blue".to_owned()));
        visit(&mut harness, name);
    }
    for name in ["tags-archived", "tags-unarchived"] {
        tag(&mut harness, TagMessage::ToggleArchived);
        visit(&mut harness, name);
    }
    harness.type_at_start(1, "mine ");
    add(&mut harness, "green blue");
    visit(&mut harness, "tags-unsaved");
    tag(&mut harness, TagMessage::Remove("green".to_owned()));
    visit(&mut harness, "tags-removed-unsaved");
    for name in ["tags-archived-unsaved", "tags-unarchived-unsaved"] {
        tag(&mut harness, TagMessage::ToggleArchived);
        visit(&mut harness, name);
    }
    harness.browser.status = None;
    harness.send(Message::Library(LibraryMessage::Open));
    visit(&mut harness, "library-tags");
}

pub(super) fn visit_sides(files: &Files, visit: Visitor<'_>) {
    let paths = [
        files.write("notes/blank.md", ""),
        files.write("notes/a.md", &format!("# One\n\n{}\n", "two ".repeat(120))),
    ];
    let mut harness = Harness::new(&paths);
    visit(&mut harness, "sides-blank");
    harness.send(Message::SetMode(Mode::Locked));
    harness.browser.status = None;
    visit(&mut harness, "sides-locked");
    harness.send(Message::SetMode(Mode::Edit));
    harness.browser.status = None;
    harness.send(Message::Split(SplitMessage::Toggle));
    visit(&mut harness, "sides-compared");
    harness.send(Message::Find(FindMessage::Open));
    for (typed, name) in [("two", "sides-find"), ("none", "sides-nothing")] {
        harness.send(Message::Find(FindMessage::Changed(typed.to_owned())));
        visit(&mut harness, name);
    }
    harness.send(Message::Find(FindMessage::Close));
    harness.browser.status = Some(Split::HeldByTwin.into());
    visit(&mut harness, "sides-held");
    harness.send(Message::SetMode(Mode::Source));
    harness.send(Message::Find(FindMessage::Open));
    visit(&mut harness, "sides-source");
}
