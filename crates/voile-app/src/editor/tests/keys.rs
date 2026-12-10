use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::widget::text_editor::{Action, Binding, Edit, KeyPress, Motion, Status};

use super::{Fixture, at};
use crate::editor::Message;
use crate::editor::view::bindings;

fn delete_word(fixture: &mut Fixture, backward: bool) -> bool {
    fixture.send(Message::DeleteWord { backward })
}

fn press(
    named: Named,
    code: Code,
    modifiers: Modifiers,
    focused: bool,
) -> Option<Binding<Message>> {
    let status = if focused {
        Status::Focused { is_hovered: false }
    } else {
        Status::Active
    };
    bindings(KeyPress {
        key: Key::Named(named),
        modified_key: Key::Named(named),
        physical_key: Physical::Code(code),
        modifiers,
        text: None,
        status,
    })
}

#[test]
fn ctrl_backspace_and_ctrl_delete_are_bound_only_while_focused() {
    assert_eq!(
        press(Named::Backspace, Code::Backspace, Modifiers::CTRL, true),
        Some(Binding::Custom(Message::DeleteWord { backward: true }))
    );
    assert_eq!(
        press(Named::Delete, Code::Delete, Modifiers::CTRL, true),
        Some(Binding::Custom(Message::DeleteWord { backward: false }))
    );
    assert_eq!(
        press(Named::Backspace, Code::Backspace, Modifiers::empty(), true),
        Some(Binding::Backspace)
    );
    assert_eq!(
        press(Named::Backspace, Code::Backspace, Modifiers::CTRL, false),
        None
    );
}

#[test]
fn ctrl_backspace_deletes_the_word_before_the_cursor_as_one_step() {
    let mut fixture = Fixture::new("# 標題\n\nhello brave world\n");
    fixture.open("hello");
    fixture.go(Motion::End);
    assert!(delete_word(&mut fixture, true));
    assert_eq!(fixture.source(), "# 標題\n\nhello brave \n");
    assert!(delete_word(&mut fixture, true));
    assert_eq!(fixture.source(), "# 標題\n\nhello \n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "# 標題\n\nhello brave \n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "# 標題\n\nhello brave world\n");
}

#[test]
fn ctrl_delete_deletes_the_word_after_the_cursor() {
    let mut fixture = Fixture::new("hello brave world\n");
    fixture.open("hello");
    assert!(delete_word(&mut fixture, false));
    assert_eq!(fixture.source(), " brave world\n");
    assert_eq!(fixture.cursor(), at(0, 0));
}

#[test]
fn a_selection_is_deleted_alone() {
    let mut fixture = Fixture::new("hello brave world\n");
    fixture.open("hello");
    fixture.go(Motion::End);
    fixture.act(Action::Select(Motion::Left));
    fixture.act(Action::Select(Motion::Left));
    assert!(delete_word(&mut fixture, true));
    assert_eq!(fixture.source(), "hello brave wor\n");
}

#[test]
fn at_the_block_edges_it_joins_like_backspace_and_delete() {
    for (backward, edit) in [(true, Edit::Backspace), (false, Edit::Delete)] {
        let source = "第一段\n\n\n第二段\n";
        let mut by_word = Fixture::new(source);
        let mut by_key = Fixture::new(source);
        for fixture in [&mut by_word, &mut by_key] {
            if backward {
                fixture.open("第二段");
            } else {
                fixture.open("第一段");
                fixture.go(Motion::End);
            }
        }
        delete_word(&mut by_word, backward);
        by_key.key(edit);
        assert_eq!(by_word.source(), by_key.source(), "backward: {backward}");
        assert_ne!(by_word.source(), source, "backward: {backward}");
    }
}

#[test]
fn a_run_of_chinese_is_deleted_as_one_word() {
    let mut fixture = Fixture::new("我說：今天很開心\n");
    fixture.open("我說");
    fixture.go(Motion::End);
    assert!(delete_word(&mut fixture, true));
    assert_eq!(fixture.source(), "我說：\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "我說：今天很開心\n");

    let mut fixture = Fixture::new("今天很開心，明天見\n");
    fixture.open("今天");
    assert!(delete_word(&mut fixture, false));
    assert_eq!(fixture.source(), "，明天見\n");
}

#[test]
fn ctrl_arrows_jump_over_runs_of_chinese_and_single_english_words() {
    let line = "abc 今天很開心，hello world";
    let mut fixture = Fixture::new(&format!("{line}\n"));
    fixture.open("abc");
    let stops = |words: &[&str]| -> Vec<usize> {
        words.iter().map(|word| line.find(word).unwrap()).collect()
    };
    let mut rightward = Vec::new();
    for _ in 0..4 {
        fixture.go(Motion::WordRight);
        rightward.push(fixture.cursor().column);
    }
    let ends: Vec<usize> = ["abc", "今天很開心", "hello", "world"]
        .iter()
        .map(|word| line.find(word).unwrap() + word.len())
        .collect();
    assert_eq!(rightward, ends);
    let mut leftward = Vec::new();
    for _ in 0..4 {
        fixture.go(Motion::WordLeft);
        leftward.push(fixture.cursor().column);
    }
    assert_eq!(leftward, stops(&["world", "hello", "今天很開心", "abc"]));
}

#[test]
fn shift_ctrl_arrows_select_a_run_of_chinese() {
    let mut fixture = Fixture::new("今天很開心\n");
    fixture.open("今天");
    fixture.go(Motion::End);
    fixture.act(Action::Select(Motion::WordLeft));
    let cursor = fixture.state.editing().unwrap().1.cursor();
    assert_eq!(cursor.position, at(0, 0));
    assert_eq!(cursor.selection, Some(at(0, "今天很開心".len())));

    fixture.go(Motion::Home);
    fixture.act(Action::Select(Motion::End));
    fixture.act(Action::Select(Motion::WordLeft));
    let cursor = fixture.state.editing().unwrap().1.cursor();
    assert_eq!((cursor.position, cursor.selection), (at(0, 0), None));
}
