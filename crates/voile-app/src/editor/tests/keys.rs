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
