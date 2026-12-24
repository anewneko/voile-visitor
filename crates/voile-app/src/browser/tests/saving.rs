use std::fs;

use iced::widget::text_editor::{Action, Motion};
use iced::{Settings, keyboard};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::mode::{act, insert};
use crate::browser::Message;
use crate::browser::input::shortcut;
use crate::browser::menu::MenuMessage;
use crate::browser::mode::Mode;
use crate::conflict::{Choice, Prompt};
use crate::render::DEFAULT_FONT;

fn ctrl_s(harness: &mut Harness) {
    let message = shortcut(
        &keyboard::Key::Character("s".into()),
        Some('s'),
        keyboard::Modifiers::CTRL,
    )
    .expect("Ctrl+S 有對應的訊息");
    harness.send(message);
}

fn save_clicks(harness: &mut Harness) -> Vec<Message> {
    harness.send(Message::Menu(MenuMessage::Open));
    let messages = clicks(harness, "儲存");
    harness.send(Message::Menu(MenuMessage::Close));
    messages
}

fn picked_save() -> Message {
    Message::Menu(MenuMessage::Pick(Box::new(Message::Save)))
}

fn clicks(harness: &Harness, label: &str) -> Vec<Message> {
    let settings = Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    };
    let mut ui = Simulator::with_size(settings, (1000.0, 700.0), harness.browser.view());
    ui.click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages()
        .filter(|message| !matches!(message, Message::DragEnded))
        .collect()
}

#[test]
fn ctrl_s_writes_crlf_files_and_clears_the_marker_and_draft() {
    let files = Files::new();
    let path = files.write("a.md", "# 標題\r\n\r\n段落\r\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    assert_eq!(harness.browser.title(), "a.md — Voile Visitor");
    harness.type_at_start(1, "新\n");
    assert!(harness.browser.title().starts_with("● a.md"));
    assert!(harness.store().load(&path).unwrap().is_some());
    ctrl_s(&mut harness);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# 標題\r\n\r\n新\r\n段落\r\n"
    );
    assert!(!harness.active().is_modified());
    assert_eq!(harness.browser.title(), "a.md — Voile Visitor");
    assert_eq!(harness.store().load(&path).unwrap(), None);
    assert!(harness.status().starts_with("已儲存"));
}

#[test]
fn saving_reports_privacy_markers_that_do_not_work() {
    let files = Files::new();
    let path = files.write(
        "a.md",
        "段落\n\n>!hunter2!<\n---\n\n- 密碼 >!hunter3\n- >!hunter4!<\n",
    );
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let name = path.display();
    harness.type_at_start(0, "改");
    ctrl_s(&mut harness);
    assert_eq!(
        harness.status(),
        format!("已儲存，有 2 處防窺沒有生效：{name}")
    );
    harness.send(Message::SetMode(Mode::Source));
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    insert(&mut harness, "\n# 標題 >!hunter5!<\n");
    ctrl_s(&mut harness);
    assert_eq!(
        harness.status(),
        format!("已儲存，有 3 處防窺沒有生效：{name}")
    );
    act(&mut harness, Action::SelectAll);
    insert(&mut harness, "密碼 >!hunter2!<\n\n---\n");
    ctrl_s(&mut harness);
    assert_eq!(harness.status(), format!("已儲存：{name}"));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "密碼 >!hunter2!<\n\n---\n"
    );
}

#[test]
fn save_button_is_enabled_only_with_unsaved_changes() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    assert_eq!(save_clicks(&mut harness), []);
    harness.type_at_start(0, "改");
    assert_eq!(save_clicks(&mut harness), [picked_save()]);
    harness.send(Message::Save);
    assert_eq!(fs::read_to_string(&path).unwrap(), "改段落\n");
    assert_eq!(save_clicks(&mut harness), []);
}

#[test]
fn undoing_back_to_the_saved_text_removes_the_draft() {
    let files = Files::new();
    let path = files.write("a.md", "段落\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "改");
    assert!(harness.store().load(&path).unwrap().is_some());
    harness.send(Message::UndoKey { redo: false });
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn external_changes_ask_before_saving_and_cancel_keeps_everything() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    fs::write(&path, "AI 改過\n").unwrap();
    ctrl_s(&mut harness);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "AI 改過\n");
    harness.send(Message::Escape);
    assert!(!harness.loaded().editor.is_editing());
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: false })
    );
    harness.send(Message::Escape);
    assert_eq!(harness.prompt(), None);
    assert!(harness.active().is_modified());
    assert!(harness.store().load(&path).unwrap().is_some());
    ctrl_s(&mut harness);
    harness.choose(Choice::KeepMine);
    assert_eq!(fs::read_to_string(&path).unwrap(), "我的原文\n");
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn taking_the_file_discards_my_edits() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    fs::write(&path, "AI 改過\n").unwrap();
    ctrl_s(&mut harness);
    assert_eq!(
        clicks(&harness, "採用檔案的（捨棄我的編輯）"),
        [Message::Prompt(harness.active().id, Choice::TakeFile)]
    );
    harness.choose(Choice::TakeFile);
    assert_eq!(harness.loaded().document.source(), "AI 改過\n");
    assert!(!harness.active().is_modified());
    assert_eq!(harness.store().load(&path).unwrap(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), "AI 改過\n");
}

#[test]
fn deleted_files_can_be_recreated_on_save() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    fs::remove_file(&path).unwrap();
    ctrl_s(&mut harness);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveMissing { closing: false })
    );
    assert!(!path.exists());
    harness.choose(Choice::Recreate);
    assert_eq!(fs::read_to_string(&path).unwrap(), "我的原文\n");
}

#[test]
fn prompts_block_editing_and_saving_until_answered() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我");
    fs::write(&path, "AI\n").unwrap();
    ctrl_s(&mut harness);
    harness.type_at_start(0, "再");
    assert_eq!(harness.loaded().document.source(), "我原文\n");
    ctrl_s(&mut harness);
    assert_eq!(fs::read_to_string(&path).unwrap(), "AI\n");
    assert_eq!(save_clicks(&mut harness), []);
}

#[test]
fn closing_a_modified_tab_asks_and_escape_cancels() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    let id = harness.active().id;
    harness.send(Message::CloseTab(id));
    assert_eq!(harness.prompt(), Some(Prompt::Close));
    assert_eq!(harness.browser.tabs.len(), 1);
    for (label, choice) in [
        ("保留草稿", Choice::KeepDraft),
        ("捨棄", Choice::Discard),
        ("取消", Choice::Cancel),
    ] {
        assert_eq!(clicks(&harness, label), [Message::Prompt(id, choice)]);
    }
    harness.send(Message::Escape);
    assert!(!harness.loaded().editor.is_editing());
    assert_eq!(harness.prompt(), Some(Prompt::Close));
    harness.send(Message::Escape);
    assert_eq!(harness.prompt(), None);
    assert!(harness.active().is_modified());
}

#[test]
fn closing_with_save_writes_the_file_and_closes() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::Save);
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "我的原文\n");
    assert_eq!(harness.store().load(&path).unwrap(), None);
}

#[test]
fn closing_with_save_and_a_conflict_closes_only_after_the_choice() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    fs::write(&path, "AI\n").unwrap();
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::Save);
    assert_eq!(
        harness.prompt(),
        Some(Prompt::SaveConflict { closing: true })
    );
    assert_eq!(harness.browser.tabs.len(), 1);
    harness.choose(Choice::KeepMine);
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "我的原文\n");
}

#[test]
fn keeping_a_draft_closes_and_discarding_forgets_the_edits() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "我的");
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::KeepDraft);
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "原文\n");
    assert_eq!(
        harness.store().load(&path).unwrap().unwrap().text,
        "我的原文\n"
    );
    assert_eq!(harness.browser.waiting_drafts, std::slice::from_ref(&path));

    harness.send(Message::FilesChosen(vec![path.clone()]));
    assert_eq!(harness.loaded().document.source(), "我的原文\n");
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::Discard);
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(harness.store().load(&path).unwrap(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), "原文\n");
    assert_eq!(
        harness.browser.waiting_drafts,
        Vec::<std::path::PathBuf>::new()
    );
}

#[test]
fn unmodified_tabs_close_without_asking() {
    let files = Files::new();
    let path = files.write("a.md", "原文\n");
    let mut harness = Harness::new(&[path]);
    harness.send(Message::CloseActiveTab);
    assert!(harness.browser.tabs.is_empty());
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app save_snapshots -- --ignored --nocapture"]
fn save_snapshots() {
    let dir = std::env::temp_dir().join("voile-wp5-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let path = files.write(
        "筆記.md",
        include_str!("../../../tests/fixtures/showcase.md"),
    );
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "改");
    let shoot = |harness: &Harness, name: &str| {
        let settings = Settings {
            default_font: DEFAULT_FONT,
            fonts: crate::render::bundled_fonts(),
            ..Settings::default()
        };
        let theme = harness.browser.theme();
        let mut ui = Simulator::with_size(settings, (1000.0, 700.0), harness.browser.view());
        let snapshot = ui.snapshot(&theme).expect("可截圖");
        assert!(
            snapshot
                .matches_image(dir.join(format!("{name}.png")))
                .expect("可寫入")
        );
    };
    shoot(&harness, "modified");
    harness.send(Message::CloseActiveTab);
    shoot(&harness, "close-prompt");
    harness.send(Message::Escape);
    harness.send(Message::ToggleTheme);
    fs::write(&path, "外部修改\n").unwrap();
    harness.send(Message::Save);
    shoot(&harness, "save-conflict-dark");
    harness.send(Message::ToggleTheme);
    harness.send(Message::Escape);
    harness.send(Message::CloseActiveTab);
    harness.choose(Choice::KeepDraft);
    shoot(&harness, "welcome-drafts");
    eprintln!("截圖：{}", dir.display());
}
