use std::fs;
use std::path::PathBuf;

use iced::keyboard::key::Named;
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness};
use super::menu_keys::press;
use super::mode::{edit, insert, shown_source};
use super::source_menu::{Kind, able, enter, entries, open, pick, right_click, select_next, text};
use super::split::{shown, split};
use crate::browser::Message;
use crate::browser::marking::{EditCommand, MarkMessage};
use crate::browser::split::SplitMessage;
use crate::browser::watching::Event;
use crate::editor;
use crate::i18n::split::Split;

const CRLF: &str =
    "\u{feff}段落  \r\n第二行\r\n\r\n* 清單\r\n\r\n\r\n| 甲 |\r\n|--|\r\n| 一 |\r\n\r\n結尾";
const KINDS: [Kind; 4] = [Kind::Whole, Kind::Block(0), Kind::Block(1), Kind::Block(2)];

fn changed(harness: &mut Harness, path: &PathBuf, source: &str) {
    fs::write(path, source).expect("可寫入");
    harness.send(Message::Watch(Event::Changed(vec![path.clone()])));
}

#[test]
fn pasting_lines_into_a_crlf_file_changes_nothing_else() {
    for (kind, before) in KINDS
        .into_iter()
        .zip(["\u{feff}", "\u{feff}", "\r\n* 清", "| 甲"])
    {
        let files = Files::new();
        let mut harness = open(&files, CRLF, kind);
        let path = files.path("a.md");
        let inside = match kind {
            Kind::Whole | Kind::Block(0) => 0,
            Kind::Block(_) => 3,
        };
        for _ in 0..inside {
            let right = iced::widget::text_editor::Motion::Right;
            super::mode::act(&mut harness, iced::widget::text_editor::Action::Move(right));
        }
        harness.clipboard.0 = Some("一\n二\r\n三".to_owned());
        right_click(&mut harness, kind);
        pick(&mut harness, "貼上");
        let expected = CRLF.replacen(before, &format!("{before}一\r\n二\r\n三"), 1);
        assert_eq!(text(&harness), expected, "{kind:?}");
        harness.send(Message::Save);
        assert_eq!(fs::read(&path).unwrap(), expected.as_bytes(), "{kind:?}");
        edit(&mut harness, editor::Message::Undo);
        assert_eq!(text(&harness), CRLF, "一次就復原：{kind:?}");
        harness.send(Message::Save);
        assert_eq!(fs::read(&path).unwrap(), CRLF.as_bytes(), "{kind:?}");
    }
}

#[test]
fn the_side_held_by_unsaved_changes_can_only_copy() {
    for kind in [Kind::Whole, Kind::Block(0)] {
        let files = Files::new();
        let path = files.write("a.md", "段落文字\n\n結尾\n");
        let mut harness = Harness::new(std::slice::from_ref(&path));
        let entry = HistoryEntry::new(path, None);
        let _ = harness.browser.insert_tab(entry);
        harness.send(split(SplitMessage::Toggle));
        let [left, right] = shown(&harness).expect("已分割");
        let held = harness.active().id;
        let other = if held == left { right } else { left };
        enter(&mut harness, kind);
        select_next(&mut harness, 2);
        harness.send(split(SplitMessage::Switch));
        assert_eq!(harness.active().id, other);
        enter(&mut harness, Kind::Block(1));
        insert(&mut harness, "改");
        harness.send(split(SplitMessage::Switch));
        assert_eq!(harness.active().id, held);

        press(&mut harness, Named::ContextMenu);
        assert_eq!(able(&harness), [false, true, false, true], "{kind:?}");
        assert_eq!(harness.browser.highlight, Some(1));
        harness.clipboard.0 = Some("原本的".to_owned());
        for command in [EditCommand::Cut, EditCommand::Paste] {
            harness.send(Message::Mark(MarkMessage::InEditor(command)));
            assert_eq!(text(&harness), "段落文字\n\n結尾\n");
            assert_eq!(harness.clipboard.0.as_deref(), Some("原本的"));
        }
        assert_ne!(
            harness.status(),
            Split::HeldByTwin.to_string(),
            "變灰的項目不會送出編輯"
        );
        harness.send(Message::Mark(MarkMessage::InEditor(EditCommand::Copy)));
        assert_eq!(harness.clipboard.0.as_deref(), Some("段落"));
    }
}

#[test]
fn a_reload_while_the_menu_is_open_never_cuts_the_old_range() {
    let files = Files::new();
    let mut harness = open(&files, "甲乙丙\n", Kind::Whole);
    let path = files.path("a.md");
    select_next(&mut harness, 2);
    right_click(&mut harness, Kind::Whole);
    changed(&mut harness, &path, "別人加的\n\n甲乙丙\n");
    assert!(harness.browser.organizer.context_open());
    pick(&mut harness, "剪下");
    assert_eq!(harness.clipboard.0.as_deref(), Some("甲乙"));
    assert_eq!(shown_source(&harness), "別人加的\n\n丙\n");
}

#[test]
fn a_reload_that_ends_the_block_editing_greys_everything_out() {
    let files = Files::new();
    let mut harness = open(&files, "甲乙丙\n", Kind::Block(0));
    let path = files.path("a.md");
    select_next(&mut harness, 2);
    right_click(&mut harness, Kind::Block(0));
    changed(&mut harness, &path, "別人改的\n");
    assert!(!harness.loaded().editor.is_editing());
    assert_eq!(able(&harness), [false; 4]);
    for command in [EditCommand::Cut, EditCommand::Copy, EditCommand::Paste] {
        harness.clipboard.0 = Some("原本的".to_owned());
        harness.send(Message::Mark(MarkMessage::InEditor(command)));
        assert_eq!(text(&harness), "別人改的\n", "{command:?}");
        assert_eq!(harness.clipboard.0.as_deref(), Some("原本的"));
    }
}

#[test]
fn a_question_on_the_tab_leaves_only_copy() {
    let files = Files::new();
    let mut harness = open(&files, "甲乙丙\n", Kind::Whole);
    let path = files.path("a.md");
    insert(&mut harness, "我的");
    select_next(&mut harness, 1);
    right_click(&mut harness, Kind::Whole);
    changed(&mut harness, &path, "別人改的\n");
    assert!(harness.prompt().is_some());
    assert_eq!(able(&harness), [false, true, false, false]);
    assert_eq!(entries(&harness).len(), 4);
    harness.clipboard.0 = Some("貼".to_owned());
    for command in [EditCommand::Cut, EditCommand::Paste] {
        harness.send(Message::Mark(MarkMessage::InEditor(command)));
        assert_eq!(text(&harness), "我的甲乙丙\n");
    }
}
