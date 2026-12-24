use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::text_editor::{Action, Edit, Motion};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, long_document};
use super::search::settings;
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::mode::Mode;
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::editor;

pub(super) fn edit(harness: &mut Harness, message: editor::Message) {
    harness.send(Message::Editor(message));
}

pub(super) fn act(harness: &mut Harness, action: Action) {
    edit(harness, editor::Message::Action(action));
}

pub(super) fn insert(harness: &mut Harness, text: &str) {
    act(
        harness,
        Action::Edit(Edit::Paste(Arc::new(text.to_owned()))),
    );
}

pub(super) fn shown_source(harness: &Harness) -> String {
    let editor = &harness.loaded().editor;
    assert!(editor.is_whole(), "應該顯示整份原文");
    editor.editing().expect("整份原文一直在編輯").1
}

fn modes(harness: &Harness) -> Vec<Mode> {
    harness.browser.tabs.iter().map(|tab| tab.mode).collect()
}

#[test]
fn every_part_of_the_switch_leads_to_its_mode() {
    let files = Files::new();
    let source = "---\ntags: [a]\n---\n# 標題\n\n>!祕密!<\n";
    let mut harness = Harness::new(&[files.write("a.md", source)]);
    for mode in [
        Mode::Source,
        Mode::Locked,
        Mode::Source,
        Mode::Edit,
        Mode::Locked,
        Mode::Edit,
    ] {
        let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
        let _ = ui
            .click(mode.label().to_string().as_str())
            .expect("找得到這一段");
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(messages.contains(&Message::SetMode(mode)), "{messages:?}");
        harness.send(Message::SetMode(mode));
        assert_eq!(harness.active().mode, mode);
        assert_eq!(harness.loaded().editor.is_whole(), mode == Mode::Source);
        if mode == Mode::Source {
            assert_eq!(shown_source(&harness), source);
        }
    }
}

#[test]
fn ctrl_e_and_the_tab_menu_lock_a_tab_showing_its_source() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", "# 甲\n")]);
    harness.send(Message::SetMode(Mode::Source));
    harness.send(Message::ToggleLock);
    assert_eq!(harness.active().mode, Mode::Locked);
    harness.send(Message::ToggleLock);
    assert_eq!(harness.active().mode, Mode::Edit);
    harness.send(Message::SetMode(Mode::Source));
    let id = harness.active().id;
    let pick = TabMenuMessage::Pick(id, TabAction::ToggleLock);
    harness.send(Message::TabMenu(pick));
    assert_eq!(harness.active().mode, Mode::Locked);
}

#[test]
fn modes_come_back_after_a_restart_and_new_tabs_start_editable() {
    let files = Files::new();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let paths: Vec<PathBuf> = ["a.md", "b.md", "c.md"]
        .map(|name| files.write(name, "# 標題\n\n段落\n"))
        .to_vec();
    let mut first = Harness::with_stores(&paths, &drafts, Some(&session));
    assert_eq!(modes(&first), [Mode::Edit; 3]);
    for (index, mode) in [(0, Mode::Locked), (1, Mode::Source)] {
        first.send(Message::TabPressed(first.browser.tabs[index].id));
        first.send(Message::SetMode(mode));
    }
    act(&mut first, Action::Move(Motion::DocumentEnd));
    first.send(Message::CloseRequested);
    drop(first);
    let second = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(modes(&second), [Mode::Locked, Mode::Source, Mode::Edit]);
    assert_eq!(shown_source(&second), "# 標題\n\n段落\n");
    assert_eq!(
        second.loaded().editor.cursor(),
        Some("# 標題\n\n段落\n".len())
    );
}

#[test]
fn saving_the_source_changes_only_what_was_typed() {
    let cases = [
        "# 甲\n\n乙\n\n丙\n",
        "# 甲\r\n\r\n乙\r\n\r\n丙\r\n",
        "# 甲\r\n\n乙\n\r\n丙\r\n\r\n",
        "\u{feff}# 甲\n\n乙\n",
        "# 甲\r\n\r\n乙",
    ];
    for source in cases {
        let files = Files::new();
        let path = files.write("a.md", source);
        let mut harness = Harness::new(std::slice::from_ref(&path));
        harness.send(Message::SetMode(Mode::Source));
        act(&mut harness, Action::Move(Motion::DocumentStart));
        act(&mut harness, Action::Move(Motion::Down));
        act(&mut harness, Action::Move(Motion::Down));
        act(&mut harness, Action::Edit(Edit::Insert('新')));
        assert!(harness.active().is_modified());
        harness.send(Message::Save);
        assert!(!harness.active().is_modified());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            source.replace('乙', "新乙")
        );
        act(&mut harness, Action::Edit(Edit::Backspace));
        harness.send(Message::Save);
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
    }
}

#[test]
fn changes_and_undo_survive_every_switch() {
    let files = Files::new();
    let source = "# 標題\r\n\r\n段落\r\n";
    let mut harness = Harness::new(&[files.write("a.md", source)]);
    harness.type_at_start(1, "一");
    let typed = harness.loaded().document.source().to_owned();
    harness.send(Message::SetMode(Mode::Source));
    assert_eq!(shown_source(&harness), typed);
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    insert(&mut harness, "二\n三");
    let both = harness.loaded().document.source().to_owned();
    assert_eq!(both, format!("{typed}二\r\n三"));
    harness.send(Message::SetMode(Mode::Locked));
    assert_eq!(harness.loaded().document.source(), both);
    harness.send(Message::SetMode(Mode::Edit));
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(harness.loaded().document.source(), typed);
    harness.send(Message::SetMode(Mode::Source));
    edit(&mut harness, editor::Message::Undo);
    assert_eq!(shown_source(&harness), source);
    assert!(!harness.active().is_modified());
    edit(&mut harness, editor::Message::Redo);
    edit(&mut harness, editor::Message::Redo);
    assert_eq!(shown_source(&harness), both);
}

#[test]
fn the_cursor_stays_and_editing_resumes_only_after_touching_the_source() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", "# 標題\n\n段落一\n\n段落二\n")]);
    harness.type_at_start(2, "字");
    let cursor = harness.loaded().editor.cursor().expect("在編輯");
    harness.send(Message::SetMode(Mode::Source));
    insert(&mut harness, "、");
    assert_eq!(harness.loaded().editor.cursor(), Some(cursor + "、".len()));
    harness.send(Message::SetMode(Mode::Edit));
    assert!(harness.loaded().editor.is_inline());
    assert_eq!(harness.loaded().editor.cursor(), Some(cursor + "、".len()));
    edit(&mut harness, editor::Message::Close);
    harness.send(Message::SetMode(Mode::Source));
    harness.send(Message::SetMode(Mode::Edit));
    assert!(!harness.loaded().editor.is_editing());
}

#[test]
fn the_reading_place_is_kept_both_ways() {
    let files = Files::new();
    let headings: Vec<String> = (0..12).map(|index| format!("第{index}節")).collect();
    let headings: Vec<&str> = headings.iter().map(String::as_str).collect();
    let front = "---\ntags: [a]\n---\n";
    let text = format!("{front}{}", long_document("長文", &headings));
    let mut harness = Harness::new(&[files.write("a.md", &text)]);
    let block = harness.heading_block("第7節");
    harness.scroll_to(block);
    assert_eq!(harness.top_block().0, block);
    for mode in [Mode::Source, Mode::Locked, Mode::Source, Mode::Edit] {
        harness.send(Message::SetMode(mode));
        let (top, within) = harness.top_block();
        assert_eq!(top, block, "{mode:?}");
        assert!(within.abs() < 3.0, "{mode:?}：{within}");
    }
}

#[test]
fn typing_far_away_brings_the_cursor_into_view() {
    let files = Files::new();
    let text = long_document("長文", &["甲", "乙", "丙", "丁", "戊", "己"]);
    let mut harness = Harness::new(&[files.write("a.md", &text)]);
    harness.send(Message::SetMode(Mode::Source));
    assert!(harness.layout().scroll_y < 40.0);
    act(&mut harness, Action::Move(Motion::DocumentEnd));
    let layout = harness.layout();
    assert!(layout.shows(layout.blocks.len() - 1), "{}", layout.scroll_y);
    act(&mut harness, Action::Move(Motion::DocumentStart));
    assert!(harness.layout().scroll_y < 40.0);
    let page = editor::Message::PageKey {
        down: true,
        select: false,
    };
    edit(&mut harness, page.clone());
    edit(&mut harness, page);
    let layout = harness.layout();
    assert!(
        layout.scroll_y > 0.4 * layout.viewport_height,
        "{}",
        layout.scroll_y
    );
    assert!(
        layout.scroll_y < 2.5 * layout.viewport_height,
        "{}",
        layout.scroll_y
    );
}

#[test]
fn escape_and_find_leave_the_source_open() {
    let files = Files::new();
    let mut harness = Harness::new(&[files.write("a.md", "# 甲\n\n乙\n")]);
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::SetMode(Mode::Source));
    assert!(!harness.active().find.open);
    harness.send(Message::Escape);
    edit(&mut harness, editor::Message::Close);
    harness.send(Message::Find(FindMessage::Open));
    assert!(!harness.active().find.open);
    assert!(harness.status().contains("原始文字"));
    assert_eq!(shown_source(&harness), "# 甲\n\n乙\n");
}
