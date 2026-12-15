use std::fs;
use std::path::PathBuf;

use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use voile_core::draft::{ContentHash, Draft};

use super::harness::{Files, Harness};
use super::links::in_library;
use crate::browser::Message;
use crate::browser::input::shortcut;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::conflict::{Choice, Prompt};

fn relocate(message: RelocateMessage) -> Message {
    Message::Links(LinkMessage::Relocate(message))
}

fn choose_destination(harness: &mut Harness, to: PathBuf) {
    let tab = harness.active().id;
    let from = harness.active_path();
    harness.send(relocate(RelocateMessage::Chosen {
        tab,
        from,
        to: Some(to),
    }));
}

fn move_prompt(harness: &Harness) -> Option<(PathBuf, PathBuf, usize)> {
    match harness.prompt()? {
        Prompt::Move(plan) => Some((plan.from, plan.to, plan.others.len())),
        _ => None,
    }
}

#[test]
fn f2_starts_moving() {
    assert_eq!(
        shortcut(&Key::Named(Named::F2), None, Modifiers::default()),
        Some(relocate(RelocateMessage::Start))
    );
}

#[test]
fn only_documents_in_a_library_can_be_moved() {
    let files = Files::new();
    let outside = files.write("elsewhere/x.md", "# 外面\n");
    files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, &[outside]);
    assert!(!harness.browser.can_move());
    harness.send(relocate(RelocateMessage::Start));
    assert!(
        harness
            .status()
            .starts_with("只有書庫內的文件可以改名或移動")
    );
    harness.send(Message::FilesChosen(vec![files.path("books/a.md")]));
    assert!(harness.browser.can_move());
}

#[test]
fn moving_asks_first_then_updates_links_and_follows_the_tab() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[到乙](b.md#乙) [圖](pic.png)\n");
    let b = files.write("books/b.md", "# 乙\n\n[回甲](a.md) ![圖](pic.png)\n");
    let mut harness = in_library(&files, &[a.clone(), b.clone()]);
    assert_eq!(harness.active_path(), a);
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.active_path(), b);
    let to = files.path("books/sub/c.md");
    choose_destination(&mut harness, to.clone());
    assert_eq!(move_prompt(&harness), Some((b.clone(), to.clone(), 1)));
    assert!(b.exists());
    harness.choose(Choice::Move);
    assert_eq!(harness.prompt(), None);
    assert!(!b.exists());
    assert_eq!(
        fs::read_to_string(&a).unwrap(),
        "# 甲\n\n[到乙](sub/c.md#乙) [圖](pic.png)\n"
    );
    let moved = "# 乙\n\n[回甲](../a.md) ![圖](../pic.png)\n";
    assert_eq!(fs::read_to_string(&to).unwrap(), moved);
    assert_eq!(harness.active_path(), to);
    assert_eq!(harness.loaded().document.source(), moved);
    assert!(!harness.active().is_modified());
    assert_eq!(harness.browser.address, to.display().to_string());
    assert!(
        harness
            .status()
            .starts_with("已移到 sub/c.md，更新了 2 份文件中的 3 個連結"),
        "{}",
        harness.status()
    );
}

#[test]
fn cancelling_leaves_everything_in_place() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    choose_destination(&mut harness, files.path("books/b.md"));
    assert!(move_prompt(&harness).is_some());
    harness.choose(Choice::Cancel);
    assert_eq!(harness.prompt(), None);
    assert!(a.exists());
    assert!(!files.path("books/b.md").exists());
    assert_eq!(harness.active_path(), a);
}

#[test]
fn existing_or_outside_destinations_are_refused_with_the_reason() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, std::slice::from_ref(&a));
    choose_destination(&mut harness, files.path("books/b.md"));
    assert_eq!(harness.prompt(), None);
    assert!(
        harness.status().contains("已經存在"),
        "{}",
        harness.status()
    );
    choose_destination(&mut harness, files.path("elsewhere/a.md"));
    assert_eq!(harness.prompt(), None);
    assert!(
        harness.status().contains("不在同一個書庫內"),
        "{}",
        harness.status()
    );
    assert!(a.exists());
}

#[test]
fn unsaved_changes_in_the_moved_document_are_refused_before_choosing() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    let mut harness = in_library(&files, &[a]);
    harness.type_at_start(0, "新");
    harness.send(relocate(RelocateMessage::Start));
    assert!(
        harness.status().starts_with("「a.md」有未存的變更"),
        "{}",
        harness.status()
    );
}

#[test]
fn unsaved_changes_in_a_linking_document_refuse_the_move() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[到乙](b.md)\n");
    let b = files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, &[a.clone(), b.clone()]);
    harness.type_at_start(0, "新");
    harness.send(Message::CycleTab { forward: true });
    choose_destination(&mut harness, files.path("books/c.md"));
    assert_eq!(harness.prompt(), None);
    assert!(
        harness.status().starts_with("「a.md」有未存的變更"),
        "{}",
        harness.status()
    );
    assert!(b.exists());
}

#[test]
fn a_draft_of_a_linking_document_refuses_the_move() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n[到乙](b.md)\n");
    let b = files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, std::slice::from_ref(&b));
    let base = ContentHash::of(fs::read(&a).unwrap());
    harness
        .store()
        .save(&Draft::new(a.clone(), base, "草稿".to_owned()))
        .unwrap();
    choose_destination(&mut harness, files.path("books/c.md"));
    assert_eq!(harness.prompt(), None);
    assert!(
        harness.status().contains("有未存的草稿"),
        "{}",
        harness.status()
    );
    assert!(b.exists());
}
