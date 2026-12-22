use iced::widget::text_editor::Motion;
use voile_core::markup::{Marker, Style};

use super::Fixture;
use crate::editor::Message;
use crate::editor::inline::Action;

fn inline(fixture: &mut Fixture, action: Action) -> bool {
    fixture.send(Message::Inline(action))
}

#[test]
fn paragraphs_and_headings_edit_inline_other_blocks_in_source() {
    let mut fixture = Fixture::new("# 標題\n\n段落\n\n- 清單\n\n```\ncode\n```\n");
    fixture.open("# 標題");
    assert!(fixture.state.is_inline());
    fixture.open("段落");
    assert!(fixture.state.is_inline());
    fixture.open("- 清單");
    assert!(!fixture.state.is_inline());
    fixture.open("```");
    assert!(!fixture.state.is_inline());
}

#[test]
fn becoming_a_list_switches_to_the_source_editor_and_stays_there() {
    let mut fixture = Fixture::new("前\n\n段落\n");
    fixture.open("段落");
    fixture.type_text("- ");
    assert_eq!(fixture.source(), "前\n\n- 段落\n");
    assert!(!fixture.state.is_inline());
    fixture.go(Motion::DocumentStart);
    fixture.act(iced::widget::text_editor::Action::Edit(
        iced::widget::text_editor::Edit::Delete,
    ));
    assert_eq!(fixture.source(), "前\n\n 段落\n");
    assert!(!fixture.state.is_inline());
}

#[test]
fn bold_wraps_the_word_and_undoes_in_one_step() {
    let mut fixture = Fixture::new("前\n\nhello world\n");
    fixture.open("hello");
    fixture.go(Motion::Right);
    assert!(inline(
        &mut fixture,
        Action::Format(Marker::Style(Style::Strong))
    ));
    assert_eq!(fixture.source(), "前\n\n**hello** world\n");
    assert!(fixture.state.is_inline());
    assert!(inline(
        &mut fixture,
        Action::Format(Marker::Style(Style::Strong))
    ));
    assert_eq!(fixture.source(), "前\n\nhello world\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "前\n\n**hello** world\n");
    fixture.send(Message::Undo);
    assert_eq!(fixture.source(), "前\n\nhello world\n");
}

#[test]
fn italic_wraps_the_selection_and_keeps_it_selected() {
    let mut fixture = Fixture::new("abc def\n");
    fixture.open("abc");
    fixture.act(iced::widget::text_editor::Action::Select(Motion::WordRight));
    assert!(inline(
        &mut fixture,
        Action::Format(Marker::Style(Style::Emphasis))
    ));
    assert_eq!(fixture.source(), "*abc* def\n");
    let (_, _, cursor) = fixture.state.editing().expect("正在編輯");
    assert_eq!(cursor.position.column, 4);
    assert_eq!(cursor.selection.map(|at| at.column), Some(1));
}

#[test]
fn escape_from_the_inline_editor_closes_it() {
    let mut fixture = Fixture::new("段落\n");
    fixture.open("段落");
    inline(&mut fixture, Action::Escape);
    assert!(fixture.state.editing().is_none());
    assert_eq!(fixture.source(), "段落\n");
}

#[test]
fn opening_by_click_waits_for_the_editor_to_place_the_cursor() {
    let mut fixture = Fixture::new("a **b** c\n");
    fixture.open("a **b**");
    assert!(fixture.state.pending_click().is_some());
    inline(
        &mut fixture,
        Action::Seek {
            source: 4,
            select: false,
        },
    );
    assert!(fixture.state.pending_click().is_none());
    assert_eq!(fixture.state.cursor(), Some(4));
}

fn selected_columns(fixture: &Fixture) -> (usize, Option<usize>) {
    let (_, _, cursor) = fixture.state.editing().expect("正在編輯");
    (cursor.position.column, cursor.selection.map(|at| at.column))
}

#[test]
fn privacy_toggles_the_word_at_the_caret_in_both_editors() {
    for (prefix, inline) in [("", true), ("- ", false)] {
        let plain = format!("{prefix}abc def\n");
        let mut fixture = Fixture::new(&plain);
        fixture.open(plain.trim_end());
        assert_eq!(fixture.state.is_inline(), inline);
        fixture.go(Motion::End);
        fixture.send(Message::TogglePrivate);
        assert_eq!(fixture.source(), plain, "游標不在字中間時不動作");
        fixture.go(Motion::Left);
        fixture.send(Message::TogglePrivate);
        assert_eq!(fixture.source(), format!("{prefix}abc >!def!<\n"));
        assert_eq!(fixture.state.is_inline(), inline);
        let column = prefix.len() + "abc >!de".len();
        assert_eq!(selected_columns(&fixture), (column, None));
        fixture.send(Message::TogglePrivate);
        assert_eq!(fixture.source(), plain);
        assert_eq!(selected_columns(&fixture), (column - 2, None));
        fixture.send(Message::Undo);
        assert_eq!(fixture.source(), format!("{prefix}abc >!def!<\n"));
        fixture.send(Message::Undo);
        assert_eq!(fixture.source(), plain);
    }
}

#[test]
fn privacy_wraps_the_selection_and_keeps_it_selected_in_both_editors() {
    for prefix in ["", "- "] {
        let plain = format!("{prefix}abc def\n");
        let mut fixture = Fixture::new(&plain);
        fixture.open(plain.trim_end());
        fixture.go(Motion::End);
        fixture.act(iced::widget::text_editor::Action::Select(Motion::WordLeft));
        fixture.send(Message::TogglePrivate);
        assert_eq!(fixture.source(), format!("{prefix}abc >!def!<\n"));
        let start = prefix.len() + "abc >!".len();
        assert_eq!(selected_columns(&fixture), (start + 3, Some(start)));
        fixture.send(Message::TogglePrivate);
        assert_eq!(fixture.source(), plain);
        assert_eq!(selected_columns(&fixture), (start + 1, Some(start - 2)));
    }
}

#[test]
fn a_whole_paragraph_made_private_stays_in_the_inline_editor() {
    let mut fixture = Fixture::new("前\n\nhunter2\n");
    fixture.open("hunter2");
    fixture.act(iced::widget::text_editor::Action::SelectAll);
    fixture.send(Message::TogglePrivate);
    assert_eq!(fixture.source(), "前\n\n>!hunter2!<\n");
    assert!(fixture.state.is_inline());
}
