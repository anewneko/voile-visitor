use std::fs;
use std::path::PathBuf;

use iced::keyboard::{Key, Modifiers};
use iced::{Point, Settings, Size};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use crate::browser::input::shortcut;
use crate::browser::mode::Mode;
use crate::browser::tab::Tab;
use crate::browser::{Browser, Message};
use crate::editor;
use crate::i18n::mode::Notice;
use crate::render::{self, DEFAULT_FONT};

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn open_first_block(harness: &mut Harness) {
    let block = harness.loaded().document.blocks()[0].id();
    harness.send(Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    }));
}

fn editing(harness: &Harness) -> bool {
    harness.loaded().editor.cursor().is_some()
}

#[test]
fn ctrl_e_toggles_the_lock() {
    let ctrl_e = |c: char| {
        shortcut(
            &Key::Character(c.to_string().into()),
            Some(c),
            Modifiers::CTRL,
        )
    };
    assert_eq!(ctrl_e('e'), Some(Message::ToggleLock));
    assert_eq!(ctrl_e('E'), Some(Message::ToggleLock));
}

#[test]
fn a_locked_tab_does_not_enter_editing_but_still_follows_links() {
    let files = Files::new();
    let a = files.write("a.md", "第一段\n\n[乙](b.md)\n");
    files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::ToggleLock);
    assert!(harness.active().is_locked());
    open_first_block(&mut harness);
    assert!(!editing(&harness));
    assert_eq!(harness.status(), Notice::Locked.to_string());
    harness.send(Message::Page(render::Message::LinkClicked(
        "b.md".to_owned(),
    )));
    assert!(harness.active_path().ends_with("b.md"));
    assert!(harness.active().is_locked(), "同一個分頁換頁後仍然鎖著");
    harness.send(Message::ToggleLock);
    open_first_block(&mut harness);
    assert!(editing(&harness));
}

#[test]
fn locking_while_editing_leaves_the_editor_and_keeps_the_unsaved_edit() {
    let files = Files::new();
    let a = files.write("a.md", "第一段\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.type_at_start(0, "新");
    assert!(editing(&harness));
    harness.send(Message::ToggleLock);
    assert!(!editing(&harness));
    assert!(harness.active().is_modified());
    assert!(
        harness.browser.title().starts_with("● 🔒 a.md"),
        "{}",
        harness.browser.title()
    );
    let draft = harness.store().load(&a).unwrap().expect("有草稿");
    assert_eq!(draft.text, "新第一段\n");

    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(harness.loaded().document.source(), "新第一段\n");
    assert_eq!(harness.status(), Notice::Locked.to_string());

    harness.send(Message::Save);
    assert_eq!(fs::read_to_string(&a).unwrap(), "新第一段\n");
    assert!(!harness.active().is_modified());
}

#[test]
fn each_tab_is_locked_on_its_own_and_new_tabs_start_unlocked() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let b = files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(&[a]);
    harness.send(Message::ToggleLock);
    harness.send(Message::FilesChosen(vec![b]));
    assert!(!harness.active().is_locked());
    let locks: Vec<bool> = harness.browser.tabs.iter().map(Tab::is_locked).collect();
    assert_eq!(locks, [true, false]);
    let labels: Vec<String> = harness
        .browser
        .tabs
        .iter()
        .map(|tab| harness.browser.marked_label(tab))
        .collect();
    assert_eq!(labels, ["🔒 a.md", "b.md"]);
}

#[test]
fn locks_come_back_after_a_restart() {
    let files = Files::new();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let paths: Vec<PathBuf> = vec![files.write("a.md", "# 甲\n"), files.write("b.md", "# 乙\n")];
    let mut first = Harness::with_stores(&paths, &drafts, Some(&session));
    first.send(Message::TabPressed(first.browser.tabs[0].id));
    first.send(Message::ToggleLock);
    first.send(Message::CloseRequested);
    drop(first);
    let second = Harness::with_stores(&[], &drafts, Some(&session));
    let locks: Vec<bool> = second.browser.tabs.iter().map(Tab::is_locked).collect();
    assert_eq!(locks, [true, false]);
}

#[test]
fn the_floating_switch_and_the_empty_document_hint_follow_the_lock() {
    let files = Files::new();
    let empty = files.write("空白.md", "");
    let mut harness = Harness::new(&[empty]);
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
    assert!(ui.find("空白文件，點這裡開始輸入").is_ok());
    let _ = ui.click("鎖定").expect("找得到鎖定按鈕");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages.contains(&Message::SetMode(Mode::Locked)),
        "{messages:?}"
    );

    harness.send(Message::ToggleLock);
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
    assert!(ui.find("鎖定").is_ok());
    assert!(harness.browser.active_locked());
    assert!(ui.find("空白文件。此分頁已鎖定編輯（Ctrl+E 解除）").is_ok());
    drop(ui);
    harness.send(Message::Editor(editor::Message::OpenEmpty));
    assert!(!editing(&harness));
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app lock_snapshots -- --ignored --nocapture"]
fn lock_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpl-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let a = files.write("鎖住的.md", "# 鎖住的分頁\n\n點區塊不會進入編輯。\n");
    let b = files.write("沒鎖的.md", "# 沒鎖的分頁\n");
    let mut harness = Harness::new(&[a, b]);
    harness.send(Message::TabPressed(harness.browser.tabs[0].id));
    harness.send(Message::ToggleLock);
    for (name, dark) in [("locked-light", false), ("locked-dark", true)] {
        if dark {
            harness.send(Message::ToggleTheme);
        }
        let browser: &Browser = &harness.browser;
        let mut ui = Simulator::with_size(settings(), (1000.0, 400.0), browser.view());
        let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
        assert!(
            snapshot
                .matches_image(dir.join(format!("{name}.png")))
                .expect("可寫入")
        );
    }
    eprintln!("截圖：{}", dir.display());
}
