use std::sync::Arc;

use voile_core::delete::RecycleError;
use voile_core::language::Reason;
use voile_core::organize::Warning;

use super::harness::{Files, Harness};
use super::language_errors::{existing, nested_tags, not_text, unwritable};
use super::language_visits::Visitor;
use super::links::in_library;
use super::marking::select_blocks;
use super::source_menu::{Kind, right_click};
use crate::browser::Message;
use crate::browser::dialog::Dialog;
use crate::browser::menu::MenuMessage;
use crate::browser::organize::{Edit, OrganizeMessage, Start, Step};
use crate::i18n::organize::Refusal;
use crate::i18n::organize_plan::Outcome;
use crate::i18n::{Clauses, Phrase};

const SOURCE: &str =
    "# One\n\nfirst [x][y]\n\n## Two\n\nsecond\n\n## Three\n\n### Four\n\nthird\n\n[y]: b.md\n";

fn send(harness: &mut Harness, message: OrganizeMessage) {
    harness.send(Message::Organize(message));
}

fn edit(harness: &mut Harness, edit: Edit) {
    send(harness, OrganizeMessage::Edit(edit));
}

fn shelf(files: &Files) -> Harness {
    let path = files.write("books/a.md", SOURCE);
    let front = "---\ntags: [cat]\nkind: note\n---\n";
    files.write(
        "books/b.md",
        &format!("{front}# Other\n\n[a](a.md#two)\n\n## Later\n"),
    );
    files.write("books/c.md", "# Third\n\n[a](a.md#two) [b](b.md)\n");
    in_library(files, &[path])
}

fn show(harness: &mut Harness, step: Step) {
    let Some(Dialog::Organize(organize)) = &mut harness.browser.dialog else {
        panic!("彈窗應開著");
    };
    organize.step = step;
}

fn plan_with(harness: &mut Harness, extra: impl IntoIterator<Item = Warning>) {
    let Some(Dialog::Organize(organize)) = &mut harness.browser.dialog else {
        panic!("彈窗應開著");
    };
    let Step::Confirm(plan) = &mut organize.step else {
        panic!("要確認");
    };
    let plan = Arc::make_mut(plan);
    plan.warnings.extend(extra);
    let unread = plan.changes[0].path.with_file_name("d.md");
    let reason = not_text(&unread);
    plan.unreadable.push((unread, reason));
}

pub(super) fn visit_moving_blocks(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files);
    select_blocks(&mut harness, (0, 0), (1, 5));
    right_click(&mut harness, Kind::Block(1));
    visit(&mut harness, "organize-selection-menu");
    harness.send(Message::Escape);
    harness.send(Message::Escape);
    right_click(&mut harness, Kind::Block(3));
    visit(&mut harness, "organize-block-menu");
    harness.send(Message::Escape);
    harness.send(Message::Menu(MenuMessage::Open));
    visit(&mut harness, "organize-more-menu");
    harness.send(Message::Menu(MenuMessage::Close));
    let start = Start::Move {
        block: Some(3),
        section: false,
    };
    send(&mut harness, OrganizeMessage::Start(start));
    visit(&mut harness, "organize-move");
    edit(&mut harness, Edit::NewFile(true));
    visit(&mut harness, "organize-move-new");
    edit(&mut harness, Edit::NewFile(false));
    edit(&mut harness, Edit::Filter("zzz".to_owned()));
    visit(&mut harness, "organize-move-nothing");
    edit(&mut harness, Edit::Filter(String::new()));
    edit(&mut harness, Edit::Target(files.path("books/b.md")));
    visit(&mut harness, "organize-move-target");
    edit(&mut harness, Edit::WholeSection(true));
    send(&mut harness, OrganizeMessage::Plan);
    visit(&mut harness, "organize-move-confirm");
    send(&mut harness, OrganizeMessage::Run);
    visit(&mut harness, "organize-move-done");
}

pub(super) fn visit_splitting(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files);
    send(&mut harness, OrganizeMessage::Start(Start::Split));
    edit(&mut harness, Edit::Level(2));
    visit(&mut harness, "organize-split");
    send(&mut harness, OrganizeMessage::Plan);
    visit(&mut harness, "organize-split-confirm");
    show(&mut harness, Step::Planning);
    visit(&mut harness, "organize-planning");
    show(&mut harness, Step::Running);
    visit(&mut harness, "organize-running");
    show(
        &mut harness,
        Step::Failed(existing(&files.path("books/a/One.md"))),
    );
    visit(&mut harness, "organize-failed");
    send(&mut harness, OrganizeMessage::Back);
    send(&mut harness, OrganizeMessage::Plan);
    send(&mut harness, OrganizeMessage::Run);
    visit(&mut harness, "organize-split-done");
}

pub(super) fn visit_merging(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files);
    send(&mut harness, OrganizeMessage::Start(Start::Merge));
    edit(&mut harness, Edit::Add(files.path("books/b.md")));
    visit(&mut harness, "organize-merge");
    send(&mut harness, OrganizeMessage::Plan);
    visit(&mut harness, "organize-merge-confirm");
    let path = files.path("books/b.md");
    let warnings = [
        Warning::TagsNotMerged {
            reason: Reason::new(nested_tags()),
        },
        Warning::LowestLevel { path: path.clone() },
        Warning::UnknownAnchors {
            path: path.clone(),
            dests: vec!["#x".to_owned(), "#y".to_owned()],
        },
        Warning::Dangling {
            path: path.clone(),
            labels: vec!["y".to_owned(), "^1".to_owned()],
        },
    ];
    plan_with(&mut harness, warnings);
    visit(&mut harness, "organize-merge-warnings");
    let shown = || path.display().to_string();
    let problems = vec![
        Outcome::KeptBecause {
            path: shown(),
            reason: RecycleError::Unsupported.into(),
        }
        .into(),
        Outcome::SkippedBecause {
            path: shown(),
            reason: unwritable(&path),
        }
        .into(),
    ];
    show(&mut harness, Step::Finished(problems));
    let done = |count| {
        Clauses(vec![
            Outcome::Merged {
                merged: 2,
                documents: count,
                links: count,
            }
            .into(),
            Outcome::Recycled { count }.into(),
            Outcome::Kept { count }.into(),
            Outcome::Destroyed { count }.into(),
            Outcome::Skipped { count }.into(),
        ])
    };
    harness.browser.status = Some(done(1).into());
    visit(&mut harness, "organize-merge-one");
    harness.browser.status = Some(done(3).into());
    visit(&mut harness, "organize-merge-many");
}

pub(super) fn visit_refusals(files: &Files, visit: Visitor<'_>) {
    let mut harness = shelf(files);
    let held = files.path("books/b.md").display().to_string();
    let refusals: [(Refusal, &str); 10] = [
        (Refusal::NoDocument, "refused-no-document"),
        (Refusal::NotInLibrary, "refused-outside"),
        (Refusal::PromptOpen, "refused-prompt"),
        (Refusal::Editing, "refused-editing"),
        (Refusal::Source, "refused-source"),
        (Refusal::NoSelection, "refused-selection"),
        (Refusal::NoHeadings, "refused-headings"),
        (Refusal::TooFew, "refused-few"),
        (Refusal::OtherLibrary, "refused-library"),
        (Refusal::Held { path: held }, "refused-held"),
    ];
    for (refusal, name) in refusals {
        harness.browser.status = Some(Phrase::from(refusal));
        visit(&mut harness, name);
    }
}
