use iced::keyboard::{Key, Modifiers};
use iced::widget::text_editor::Action;
use iced::{Point, Size};
use voile_core::markup::Style;

use super::harness::{Files, Harness};
use crate::browser::Message;
use crate::browser::input::shortcut;
use crate::browser::marking::{MarkMessage, query_of};
use crate::browser::menu::Entry;
use crate::editor;
use crate::render::{self, PieceKey, Selection, Spot};

fn select(harness: &mut Harness, from: usize, to: usize) {
    let spot = |offset| Spot {
        key: PieceKey { block: 0, piece: 0 },
        offset,
    };
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(from),
        focus: spot(to),
    }))));
}

fn source(harness: &Harness) -> &str {
    harness.loaded().document.source()
}

fn labels(harness: &mut Harness) -> Vec<(String, bool)> {
    harness.browser.prepare_text_actions();
    harness
        .browser
        .text_entries()
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Item { label, action, .. } => Some((label, action.is_some())),
            Entry::Separator => None,
        })
        .collect()
}

fn open(text: &str) -> (Files, Harness) {
    let files = Files::new();
    let path = files.write("a.md", text);
    let harness = Harness::new(std::slice::from_ref(&path));
    (files, harness)
}

#[test]
fn ctrl_shift_p_asks_to_toggle_privacy() {
    let key = Key::Character("p".into());
    assert_eq!(
        shortcut(&key, Some('p'), Modifiers::CTRL | Modifiers::SHIFT),
        Some(Message::Mark(MarkMessage::PrivateKey))
    );
    assert_eq!(shortcut(&key, Some('p'), Modifiers::CTRL), None);
}

#[test]
fn the_selection_is_wrapped_as_one_undoable_edit() {
    let (_files, mut harness) = open("密碼：hunter2 結束\n");
    let start = "密碼：".len();
    select(&mut harness, start, start + 7);
    assert_eq!(
        labels(&mut harness),
        [
            ("複製".to_owned(), true),
            ("在書庫搜尋選取的文字".to_owned(), true),
            ("防窺".to_owned(), true),
            ("粗體".to_owned(), true),
            ("斜體".to_owned(), true),
        ]
    );
    harness.send(Message::Mark(MarkMessage::PrivateKey));
    assert_eq!(source(&harness), "密碼：>!hunter2!< 結束\n");
    assert!(harness.loaded().editor.is_modified());
    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(source(&harness), "密碼：hunter2 結束\n");
}

#[test]
fn a_private_selection_offers_to_remove_the_markers() {
    let (_files, mut harness) = open("密碼：>!hunter2!< 結束\n");
    let start = "密碼：h".len();
    select(&mut harness, start, start + 3);
    assert!(labels(&mut harness).contains(&("取消防窺".to_owned(), true)));
    harness.send(Message::Mark(MarkMessage::Private));
    assert_eq!(source(&harness), "密碼：hunter2 結束\n");
}

#[test]
fn bold_and_italic_toggle_on_the_selection() {
    let (_files, mut harness) = open("一般 粗體 文字\n");
    let start = "一般 ".len();
    select(&mut harness, start, start + "粗體".len());
    harness.send(Message::Mark(MarkMessage::Style(Style::Strong)));
    assert_eq!(source(&harness), "一般 **粗體** 文字\n");
    select(&mut harness, start, start + "粗".len());
    assert!(labels(&mut harness).contains(&("取消粗體".to_owned(), true)));
    harness.send(Message::Mark(MarkMessage::Style(Style::Strong)));
    assert_eq!(source(&harness), "一般 粗體 文字\n");
}

#[test]
fn a_locked_tab_greys_out_the_edits_and_refuses_them() {
    let (_files, mut harness) = open("密碼：hunter2\n");
    harness.send(Message::ToggleLock);
    select(&mut harness, 0, "密碼".len());
    let labels = labels(&mut harness);
    assert!(labels.contains(&("複製".to_owned(), true)));
    assert!(labels.contains(&("防窺".to_owned(), false)));
    assert!(labels.contains(&("粗體".to_owned(), false)));
    harness.send(Message::Mark(MarkMessage::Private));
    assert_eq!(source(&harness), "密碼：hunter2\n");
    assert!(harness.status().contains("鎖定"));
}

#[test]
fn without_a_selection_there_are_no_text_items() {
    let (_files, mut harness) = open("文字\n");
    assert_eq!(labels(&mut harness), Vec::<(String, bool)>::new());
}

#[test]
fn the_shortcut_wraps_the_selection_inside_the_block_editor() {
    let (_files, mut harness) = open("第一段\n\n密碼 hunter2\n");
    let block = harness.loaded().document.blocks()[1].id();
    harness.send(Message::Editor(editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: Size::new(100.0, 20.0),
    }));
    harness.send(Message::Editor(editor::Message::Action(Action::SelectAll)));
    harness.send(Message::Mark(MarkMessage::PrivateKey));
    assert_eq!(source(&harness), "第一段\n\n>!密碼 hunter2!<\n");
    assert!(harness.loaded().editor.is_editing());
    harness.send(Message::Mark(MarkMessage::PrivateKey));
    assert_eq!(source(&harness), "第一段\n\n密碼 hunter2\n");
    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(source(&harness), "第一段\n\n>!密碼 hunter2!<\n");
}

#[test]
fn search_queries_keep_phrases_together() {
    assert_eq!(query_of("  hunter2 ").as_deref(), Some("hunter2"));
    assert_eq!(query_of("帳號\n密碼").as_deref(), Some("「帳號 密碼」"));
    assert_eq!(query_of(" \n "), None);
}
