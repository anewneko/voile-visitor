use iced::widget::text_editor::{Action, Edit, Motion};

use super::{Fixture, at};
use crate::editor::Message;

#[test]
fn undo_and_redo_work_across_blocks() {
    let original = "abc\n\ndef\n";
    let mut fixture = Fixture::new(original);
    fixture.open("abc");
    fixture.go(Motion::DocumentEnd);
    fixture.type_text("12");
    fixture.go(Motion::Down);
    assert_eq!(fixture.editing(), "def");
    assert_eq!(fixture.cursor(), at(0, 3));
    fixture.type_text("X");
    fixture.send(Message::Close);
    assert_eq!(fixture.source(), "abc12\n\ndefX\n");

    assert!(fixture.send(Message::Undo));
    assert_eq!(fixture.source(), "abc12\n\ndef\n");
    assert_eq!(fixture.editing(), "def");
    assert_eq!(fixture.cursor(), at(0, 3));

    assert!(fixture.send(Message::Undo));
    assert_eq!(fixture.source(), original);
    assert_eq!(fixture.editing(), "abc");
    assert_eq!(fixture.cursor(), at(0, 3));
    assert!(!fixture.state.is_modified());
    assert!(!fixture.send(Message::Undo));

    assert!(fixture.send(Message::Redo));
    assert_eq!(fixture.source(), "abc12\n\ndef\n");
    assert_eq!(fixture.cursor(), at(0, 5));
    assert!(fixture.send(Message::Redo));
    assert_eq!(fixture.source(), "abc12\n\ndefX\n");
    assert_eq!(fixture.editing(), "defX");
    assert!(!fixture.send(Message::Redo));
}

#[test]
fn enter_and_cursor_moves_split_undo_steps() {
    let mut fixture = Fixture::new("x\n");
    fixture.open("x");
    fixture.go(Motion::DocumentEnd);
    fixture.type_text("ab\ncd");
    fixture.go(Motion::Left);
    fixture.type_text("Z");
    assert_eq!(fixture.source(), "xab\ncZd\n");
    let undo = |fixture: &mut Fixture| {
        fixture.send(Message::Undo);
        fixture.source().to_owned()
    };
    assert_eq!(undo(&mut fixture), "xab\ncd\n");
    assert_eq!(undo(&mut fixture), "xab\n\n");
    assert_eq!(undo(&mut fixture), "xab\n");
    assert_eq!(undo(&mut fixture), "x\n");
}

#[test]
fn undo_restores_a_split_and_a_merge() {
    let original = "ab\n\ncd\n";
    let mut fixture = Fixture::new(original);
    fixture.open("cd");
    fixture.key(Edit::Backspace);
    assert_eq!(fixture.source(), "ab\ncd\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), original);
    assert_eq!(fixture.editing(), "cd");
    assert_eq!(fixture.cursor(), at(0, 0));

    fixture.go(Motion::DocumentEnd);
    fixture.type_text("\n\nef");
    assert_eq!(fixture.source(), "ab\n\ncd\n\nef\n");
    fixture.send(Message::Undo);
    fixture.send(Message::Undo);
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), original);
}

#[test]
fn undoing_a_whole_new_paragraph_keeps_the_editor_nearby() {
    let mut fixture = Fixture::new("ab\n");
    fixture.open("ab");
    fixture.go(Motion::DocumentEnd);
    fixture.type_text("\n\nnew");
    fixture.send(Message::Close);
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "ab\n\n\n");
    assert!(fixture.editing().starts_with("ab"));
}

#[test]
fn deleting_a_selection_is_its_own_step() {
    let mut fixture = Fixture::new("hello world\n");
    fixture.open("hello");
    fixture.act(Action::SelectAll);
    fixture.type_text("hi");
    assert_eq!(fixture.source(), "hi\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "h\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "hello world\n");
}

#[test]
fn editing_every_showcase_block_leaves_other_bytes_untouched() {
    let lf = include_str!("../../../tests/fixtures/showcase.md");
    for original in [lf.to_owned(), lf.replace('\n', "\r\n")] {
        every_block_round_trips(&original);
    }
}

fn every_block_round_trips(original: &str) {
    let count = Fixture::new(original).document.blocks().len();
    for index in 0..count {
        let mut fixture = Fixture::new(original);
        let block = fixture.document.blocks()[index].clone();
        let end = block.range().end;
        let newline = fixture.document.line_ending().as_str();
        fixture.send(Message::Open {
            block: block.id(),
            at: iced::Point::ORIGIN,
            size: iced::Size::new(100.0, 20.0),
        });
        fixture.go(Motion::DocumentEnd);
        fixture.type_text("測試\n\nxyz");
        fixture.key(Edit::Backspace);
        fixture.key(Edit::Backspace);
        fixture.send(Message::Close);
        let expected = format!(
            "{}測試{newline}{newline}x{}",
            &original[..end],
            &original[end..]
        );
        assert_eq!(fixture.source(), expected, "第 {index} 個區塊");
        for _ in 0..5 {
            assert!(fixture.send(Message::Undo), "第 {index} 個區塊");
        }
        assert_eq!(fixture.source(), original, "第 {index} 個區塊");
        assert!(!fixture.state.is_modified());
        for _ in 0..5 {
            fixture.send(Message::Redo);
        }
        assert_eq!(fixture.source(), expected, "第 {index} 個區塊");
    }
}
