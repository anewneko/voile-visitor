use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use voile_core::disk::SlowDisk;

use super::harness::{Files, Harness};
use super::language_errors::{lost_draft, skipped, unwritable};
use super::language_library::denied;
use super::language_visits::Visitor;
use super::search::with_libraries;
use crate::browser::Message;
use crate::browser::batch::{Action, BatchMessage, Panel};
use crate::browser::dialog::Dialog;
use crate::browser::loading::Arrival;
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;
use crate::i18n::Phrase;
use crate::i18n::saving::{Draft, Outside, Save};

fn send(harness: &mut Harness, message: BatchMessage) {
    harness.send(Message::Search(SearchMessage::Batch(message)));
}

fn all_selected(files: &Files) -> Harness {
    let front = "---\ntags: [cat, science fiction]\n---\n";
    let lines = "A cat sat by the window all afternoon.\n\n".repeat(6);
    files.write("books/a.md", &format!("{front}# One\n\n{lines}"));
    files.write("books/b.md", &format!("{front}# Two\n\ndog\n"));
    let open = files.write("books/c.md", &format!("{front}# Three\n\ncat\n"));
    files.write("books/d.md", "---\ntags: [dog]\n---\n# Four\n\ncat\n");
    let mut harness = with_libraries(files, &[open], &["books"]);
    harness.type_at_start(1, "mine");
    harness.send(Message::Escape);
    harness.send(Message::Tagging(TagMessage::Filter("cat".to_owned())));
    send(&mut harness, BatchMessage::SelectAll);
    harness
}

pub(super) fn visit_batch(files: &Files, visit: Visitor<'_>) {
    let mut harness = all_selected(files);
    visit(&mut harness, "batch-selected");
    for (action, panel, question, done) in [
        (
            Action::AddTags,
            "batch-add",
            "batch-add-confirm",
            "batch-add-done",
        ),
        (
            Action::RemoveTags,
            "batch-remove",
            "batch-remove-confirm",
            "batch-remove-done",
        ),
        (
            Action::Archive,
            "",
            "batch-archive-confirm",
            "batch-archive-done",
        ),
        (
            Action::Unarchive,
            "",
            "batch-unarchive-confirm",
            "batch-unarchive-done",
        ),
    ] {
        send(&mut harness, BatchMessage::Open(action));
        if !panel.is_empty() {
            visit(&mut harness, panel);
            let tags = "cat \"science fiction\"".to_owned();
            send(&mut harness, BatchMessage::Input(tags));
            send(&mut harness, BatchMessage::Submit);
        }
        visit(&mut harness, question);
        send(&mut harness, BatchMessage::Confirm);
        visit(&mut harness, done);
        send(
            &mut harness,
            BatchMessage::Done(action, Arc::new(Err(denied()))),
        );
        visit(&mut harness, "batch-failed");
    }
    let paths = ["a", "b", "c", "d"].map(|name| files.path(&format!("books/{name}.md")));
    let report = skipped(paths.each_ref().map(PathBuf::as_path));
    send(&mut harness, BatchMessage::Done(Action::AddTags, report));
    visit(&mut harness, "batch-skipped");
}

pub(super) fn visit_replacing(files: &Files, visit: Visitor<'_>) {
    let mut harness = all_selected(files);
    let load =
        |harness: &mut Harness, loading| match &mut harness.browser.search_page_mut().batch.panel {
            Panel::Replace(state) => state.loading = loading,
            other => panic!("應該開了取代的面板：{other:?}"),
        };
    send(&mut harness, BatchMessage::Open(Action::Replace));
    visit(&mut harness, "replace-empty");
    load(&mut harness, true);
    visit(&mut harness, "replace-loading");
    load(&mut harness, false);
    for (find, with, name) in [
        ("cat", "", "replace-deleted"),
        ("none", "x", "replace-nothing"),
        ("cat", "tiger", "replace-preview"),
    ] {
        send(&mut harness, BatchMessage::Find(find.to_owned()));
        send(&mut harness, BatchMessage::With(with.to_owned()));
        send(&mut harness, BatchMessage::Submit);
        visit(&mut harness, name);
    }
    send(&mut harness, BatchMessage::Apply);
    visit(&mut harness, "replace-confirm");
    fs::write(files.path("books/a.md"), "# One\n\ncat\n").unwrap();
    send(&mut harness, BatchMessage::Confirm);
    visit(&mut harness, "replace-done");
    harness.send(Message::Tagging(TagMessage::Filter("dog".to_owned())));
    visit(&mut harness, "batch-outside");
}

pub(super) fn visit_saving(files: &Files, visit: Visitor<'_>) {
    let paths = ["a.md", "b.md", "c.md"].map(|name| files.write(name, "# One\n"));
    let mut harness = Harness::new(&paths);
    let ids: Vec<_> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    harness.type_at_start(0, "mine ");
    harness.send(Message::Escape);
    harness.browser.dialog = Some(Dialog::CloseTabs(ids.clone()));
    visit(&mut harness, "close-tabs");
    harness.browser.dialog = None;
    let id = harness.active().id;
    let history = harness.active().history.clone();
    let held = SlowDisk::held(&harness.active_path());
    let _ = harness.browser.load(id, history, Arrival::Plain);
    let tab = harness.browser.tab_mut(id).unwrap();
    tab.loading.as_mut().unwrap().slow = true;
    visit(&mut harness, "loading");
    harness.browser.tab_mut(id).unwrap().loading = None;
    drop(held);
    harness.send(Message::CloseDialog);
    harness.send(Message::TabPressed(ids[0]));
    harness.send(Message::DragEnded);
    harness.type_at_start(0, "mine ");
    harness.send(Message::Escape);
    harness.browser.dialog = Some(Dialog::CloseTabs(ids));
    visit(&mut harness, "close-tabs-two");
    harness.send(Message::CloseDialog);
    let path = || files.path("a.md").display().to_string();
    let name = "a.md".to_owned();
    let draft = files.path("draft.json");
    let error = || lost_draft(&draft);
    let unsaved = unwritable(&files.path("a.md"));
    let problem = Draft::NoFolder.into();
    let (count, many) = (1, 3);
    let notices: [(Phrase, &str); 17] = [
        (Draft::NoFolder.into(), "draft-no-folder"),
        (Draft::Restored { path: path() }.into(), "draft-restored"),
        (Draft::NoneClosed { error: error() }.into(), "draft-none"),
        (Draft::Clashing { name }.into(), "draft-clashing"),
        (Draft::NotClosed { error: error() }.into(), "draft-open"),
        (Draft::NotLeft { error: error() }.into(), "draft-stayed"),
        (Draft::ExitBlocked { problem }.into(), "draft-exit"),
        (Save::Failed { error: unsaved }.into(), "save-failed"),
        (Save::Done { path: path() }.into(), "save-done"),
        (
            Save::DoneExposed {
                count,
                path: path(),
            }
            .into(),
            "save-exposed",
        ),
        (Save::DraftLeft { error: error() }.into(), "save-draft"),
        (
            Save::DraftLeftExposed {
                count: many,
                error: error(),
            }
            .into(),
            "save-draft-exposed",
        ),
        (
            Outside::Reloaded { path: path() }.into(),
            "outside-reloaded",
        ),
        (Outside::Unsaved { path: path() }.into(), "outside-unsaved"),
        (
            Outside::GoneWithoutDraft { error: error() }.into(),
            "outside-gone",
        ),
        (
            Outside::GoneWithDraft { path: path() }.into(),
            "outside-draft",
        ),
        (Draft::NoFolder.into(), "draft-cannot-write"),
    ];
    for (notice, name) in notices {
        harness.browser.status = Some(notice);
        visit(&mut harness, name);
    }
}
