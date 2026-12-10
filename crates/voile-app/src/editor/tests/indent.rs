use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::widget::text_editor::{Action, Binding, KeyPress, Motion, Status};

use super::{Fixture, at};
use crate::editor::Message;
use crate::editor::view::bindings;

fn tab(modifiers: Modifiers, focused: bool) -> Option<Binding<Message>> {
    let status = if focused {
        Status::Focused { is_hovered: false }
    } else {
        Status::Active
    };
    bindings(KeyPress {
        key: Key::Named(Named::Tab),
        modified_key: Key::Named(Named::Tab),
        physical_key: Physical::Code(Code::Tab),
        modifiers,
        text: Some("\t".into()),
        status,
    })
}

fn indent(fixture: &mut Fixture, outdent: bool) -> bool {
    fixture.send(Message::Indent { outdent })
}

#[test]
fn tab_and_shift_tab_are_bound_only_while_focused_and_without_ctrl() {
    assert_eq!(
        tab(Modifiers::empty(), true),
        Some(Binding::Custom(Message::Indent { outdent: false }))
    );
    assert_eq!(
        tab(Modifiers::SHIFT, true),
        Some(Binding::Custom(Message::Indent { outdent: true }))
    );
    assert_eq!(tab(Modifiers::CTRL, true), None);
    assert_eq!(tab(Modifiers::CTRL | Modifiers::SHIFT, true), None);
    assert_eq!(tab(Modifiers::empty(), false), None);
}

#[test]
fn tab_indents_the_cursor_line_by_two_spaces_as_one_step() {
    let source = "# 標題\n\n- 項目一\n- 項目二\n\n結尾\n";
    let mut fixture = Fixture::new(source);
    fixture.open("- 項目一");
    fixture.go(Motion::Down);
    fixture.go(Motion::End);
    assert!(indent(&mut fixture, false));
    assert_eq!(fixture.source(), "# 標題\n\n- 項目一\n  - 項目二\n\n結尾\n");
    assert_eq!(fixture.cursor(), at(1, "  - 項目二".len()));
    fixture.assert_untouched_outside(source.find("- 項目二").unwrap(), "\n\n結尾\n".len());
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), source);
    fixture.send(Message::Redo);
    assert_eq!(fixture.source(), "# 標題\n\n- 項目一\n  - 項目二\n\n結尾\n");
}

#[test]
fn a_selection_indents_every_line_it_touches_but_skips_blank_lines() {
    let source = "```\na\n\nb\nc\n```\n";
    let mut fixture = Fixture::new(source);
    fixture.open("```");
    fixture.go(Motion::Down);
    fixture.go(Motion::Right);
    for _ in 0..3 {
        fixture.act(Action::Select(Motion::Down));
    }
    fixture.act(Action::Select(Motion::Home));
    assert!(indent(&mut fixture, false));
    assert_eq!(fixture.source(), "```\n  a\n\n  b\nc\n```\n");
    let cursor = fixture.state.editing().unwrap().1.cursor();
    assert_eq!(cursor.position, at(4, 0));
    assert_eq!(cursor.selection, Some(at(1, 3)));
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), source);
}

#[test]
fn shift_tab_removes_up_to_two_spaces_or_one_tab() {
    let source = "```\n    four\n\ttab\n one\nnone\n```\n";
    let mut fixture = Fixture::new(source);
    fixture.open("```");
    fixture.go(Motion::Down);
    for _ in 0..3 {
        fixture.act(Action::Select(Motion::Down));
    }
    fixture.act(Action::Select(Motion::End));
    assert!(indent(&mut fixture, true));
    assert_eq!(fixture.source(), "```\n  four\ntab\none\nnone\n```\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), source);
}

#[test]
fn shift_tab_moves_the_cursor_with_the_text_and_does_nothing_without_indentation() {
    let mut fixture = Fixture::new("   段落\n");
    fixture.open("   段落");
    fixture.go(Motion::End);
    assert!(indent(&mut fixture, true));
    assert_eq!(fixture.source(), " 段落\n");
    assert_eq!(fixture.cursor(), at(0, " 段落".len()));
    assert!(indent(&mut fixture, true));
    assert!(!indent(&mut fixture, true));
    assert_eq!(fixture.source(), "段落\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), " 段落\n");
}
