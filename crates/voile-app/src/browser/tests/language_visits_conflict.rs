use std::fs;

use iced::Size;
use iced::widget::image::Handle;
use voile_core::diff::Side;
use voile_core::language::Reason;

use super::harness::{Files, Harness};
use super::language_errors::{incomparable, lost_draft};
use super::language_visits::Visitor;
use super::links::in_library;
use crate::browser::Message;
use crate::browser::imaging::ImageMessage;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::browser::split::SplitMessage;
use crate::conflict::{Choice, Prompt};
use crate::i18n::Phrase;
use crate::i18n::conflict::Notice;
use crate::i18n::images::Failure;
use crate::images::ImageKey;
use crate::render::Picture;

fn ask(harness: &mut Harness, prompt: Prompt) {
    let loaded = harness.browser.tabs[0].content.loaded_mut();
    loaded.expect("文件已載入").prompt = Some(prompt);
}

pub(super) fn visit_questions(files: &Files, visit: Visitor<'_>) {
    let path = files.write("books/a.md", "# One\n\ntwo\n");
    files.write("books/b.md", "[one](a.md)\n");
    let mut harness = in_library(files, std::slice::from_ref(&path));
    let draft = String::new();
    for (prompt, name) in [
        (Prompt::Close, "question-close"),
        (Prompt::SaveConflict { closing: false }, "question-changed"),
        (Prompt::SaveMissing { closing: false }, "question-gone"),
        (Prompt::DraftConflict { draft }, "question-draft"),
    ] {
        ask(&mut harness, prompt);
        visit(&mut harness, name);
    }
    harness.browser.tabs[0].content.loaded_mut().unwrap().prompt = None;
    let chosen = RelocateMessage::Chosen {
        tab: harness.active().id,
        from: path,
        to: Some(files.path("books/c.md")),
    };
    harness.send(Message::Links(LinkMessage::Relocate(chosen)));
    visit(&mut harness, "question-move");
    let mut moving = harness.prompt().expect("要確認移動");
    let names = ["books/x.md", "books/y.md"];
    for (index, name) in names.into_iter().enumerate() {
        let Prompt::Move(plan) = &mut moving else {
            panic!("要確認移動");
        };
        let missing = Reason::new(std::io::Error::other("denied"));
        plan.unreadable.push((files.path(name), missing));
        ask(&mut harness, moving.clone());
        visit(
            &mut harness,
            ["question-move-one", "question-move-two"][index],
        );
    }
}

pub(super) fn visit_comparing(files: &Files, visit: Visitor<'_>) {
    let lines = "same line\n\n".repeat(12);
    let path = files.write("a.md", &format!("# One\n\ntwo\n\n{lines}three\n\nfour\n"));
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "mine ");
    let theirs = format!("# One\n\nWritten by another app.\n\n{lines}four\n\nfive\n");
    fs::write(&path, theirs).unwrap();
    harness.send(Message::Save);
    visit(&mut harness, "compare-asked");
    harness.choose(Choice::Compare);
    visit(&mut harness, "compare");
    harness.choose(Choice::Pick(0, Side::Mine));
    harness.choose(Choice::Pick(1, Side::Theirs));
    visit(&mut harness, "compare-chosen");
    harness.choose(Choice::PickAll(Side::Mine));
    harness.choose(Choice::Apply);
    visit(&mut harness, "compare-applied");
    let shown = path.display().to_string();
    let (error, problem) = (incomparable(&path), lost_draft(&path));
    let notices: [(Phrase, &str); 3] = [
        (Notice::CannotCompare { error }.into(), "compare-failed"),
        (Notice::MergedSame { path: shown }.into(), "compare-same"),
        (
            Notice::MergedWithoutDraft { error: problem }.into(),
            "compare-draft",
        ),
    ];
    for (notice, name) in notices {
        harness.browser.status = Some(notice);
        visit(&mut harness, name);
    }
    let path = files.write("b.md", "# One\n\ntwo\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(1, "mine ");
    fs::write(&path, "# One\r\n\r\nmine two\r\n").unwrap();
    harness.send(Message::Save);
    harness.choose(Choice::Compare);
    visit(&mut harness, "compare-identical");
}

pub(super) fn visit_pictures(files: &Files, visit: Visitor<'_>) {
    let web = |name: &str| format!("http://127.0.0.1:1/{name}.png");
    let text = format!("# One\n\n![Map]({})\n\n![]({})\n", web("a"), web("b"));
    let one = files.write("one.md", &format!("![Map]({})\n", web("a")));
    let path = files.write("a.md", &text);
    let mut harness = Harness::new(&[]);
    harness.browser.images.cache = None;
    harness.send(Message::FilesChosen(vec![one]));
    visit(&mut harness, "pictures-one");
    harness.send(Message::FilesChosen(vec![path]));
    visit(&mut harness, "pictures-waiting");
    harness.send(Message::Split(SplitMessage::Toggle));
    visit(&mut harness, "pictures-sides");
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    let all = names.map(|name| format!("![Map]({name}.png)\n"));
    let path = files.write("all.md", &all.join("\n"));
    let mut harness = Harness::new(&[path]);
    let error = || "denied".to_owned();
    let states = [
        Picture::Loading,
        Picture::Blocked,
        Picture::Failed(Failure::LargeFile),
        Picture::Failed(Failure::Unreadable { error: error() }),
        Picture::Failed(Failure::TooLarge {
            width: 90_000,
            height: 90_000,
        }),
        Picture::Failed(Failure::Damaged { error: error() }),
        Picture::Failed(Failure::Refused { code: 503 }),
        Picture::Failed(Failure::NoServer),
        Picture::Failed(Failure::Gone),
        Picture::Ready {
            handle: Handle::from_rgba(1, 1, vec![0, 0, 0, 255]),
            size: Size::new(1.0, 1.0),
        },
    ];
    for (name, state) in names.into_iter().zip(states) {
        let key = ImageKey::Local(files.path(&format!("{name}.png")));
        harness.send(Message::Images(ImageMessage::Loaded(key, state)));
    }
    visit(&mut harness, "pictures-states");
}
