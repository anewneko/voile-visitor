use crate::document::SourceRange;
use crate::markup::{Marker, Style, Toggled, apply_edits, toggle_marker};

const BOLD: Marker = Marker::Style(Style::Strong);
const ITALIC: Marker = Marker::Style(Style::Emphasis);

type Span = std::ops::Range<usize>;

fn apply(text: &str, toggled: &Toggled) -> (String, Span) {
    (
        apply_edits(text, std::slice::from_ref(&toggled.edit)),
        toggled.selection.to_range(),
    )
}

fn select(text: &str, selection: Span, marker: Marker) -> Option<(String, Span)> {
    toggle_marker(text, selection.into(), None, marker).map(|toggled| apply(text, &toggled))
}

fn caret(text: &str, at: usize, word: Option<Span>, marker: Marker) -> Option<(String, Span)> {
    let word = word.map(SourceRange::from);
    toggle_marker(text, SourceRange::new(at, at), word, marker).map(|toggled| apply(text, &toggled))
}

fn result(text: &str, selection: Span) -> (String, Span) {
    (text.to_owned(), selection)
}

#[test]
fn selection_is_wrapped_without_its_surrounding_spaces() {
    assert_eq!(
        select("a bc d", 1..5, BOLD),
        Some(result("a **bc** d", 4..6))
    );
}

#[test]
fn selection_inside_a_styled_range_removes_its_markers() {
    let source = "a **bc** d";
    assert_eq!(select(source, 4..6, BOLD), Some(result("a bc d", 2..4)));
    assert_eq!(select(source, 2..8, BOLD), Some(result("a bc d", 2..4)));
    assert_eq!(select(source, 1..9, BOLD), Some(result("a bc d", 2..4)));
}

#[test]
fn caret_inside_a_styled_range_removes_its_markers() {
    let source = "a **bc** d";
    assert_eq!(
        caret(source, 5, Some(4..6), BOLD),
        Some(result("a bc d", 3..3))
    );
    assert_eq!(caret(source, 2, None, BOLD), Some(result("a bc d", 2..2)));
    assert_eq!(caret(source, 8, None, BOLD), Some(result("a bc d", 4..4)));
}

#[test]
fn caret_inside_a_word_wraps_the_word() {
    assert_eq!(
        caret("ab cd", 4, Some(3..5), BOLD),
        Some(result("ab **cd**", 6..6))
    );
    assert_eq!(
        caret("`ab`", 2, Some(1..3), BOLD),
        Some(result("`**ab**`", 4..4))
    );
}

#[test]
fn caret_between_words_inserts_an_empty_pair() {
    assert_eq!(
        caret("ab cd", 2, None, ITALIC),
        Some(result("ab** cd", 3..3))
    );
    assert_eq!(caret("", 0, None, BOLD), Some(result("****", 2..2)));
    assert_eq!(select("a   b", 1..4, BOLD), Some(result("a****   b", 3..3)));
}

#[test]
fn privacy_wraps_and_unwraps_a_selection() {
    let (wrapped, plain) = ("pw: >!hunter2!<", "pw: hunter2");
    assert_eq!(
        select(plain, 4..11, Marker::Private),
        Some(result(wrapped, 6..13))
    );
    assert_eq!(
        select(wrapped, 6..13, Marker::Private),
        Some(result(plain, 4..11))
    );
}

#[test]
fn privacy_at_a_caret_needs_a_word() {
    let private = Marker::Private;
    assert_eq!(
        caret("pw: hunter2", 6, Some(4..11), private),
        Some(result("pw: >!hunter2!<", 8..8))
    );
    assert_eq!(
        caret("pw: >!hunter2!<", 8, Some(6..13), private),
        Some(result("pw: hunter2", 6..6))
    );
    assert_eq!(caret("pw: hunter2", 3, None, private), None);
    assert_eq!(caret("", 0, None, private), None);
    assert_eq!(select("a   b", 1..4, private), None);
    assert_eq!(
        caret("值 `ab` 尾", 6, Some(5..7), private),
        Some(result("值 >!`ab`!< 尾", 8..8))
    );
    assert_eq!(caret("[a](bcd.md)", 5, Some(4..7), private), None);
}

#[test]
fn selections_follow_the_shared_wrapping_rules() {
    assert_eq!(
        select("a **b** c", 0..9, BOLD),
        Some(result("**a b c**", 2..7))
    );
    assert_eq!(
        select("# 標題", 0..8, BOLD),
        Some(result("# **標題**", 4..10))
    );
    assert_eq!(select("a [bc](d.md) e", 0..4, BOLD), None);
    assert_eq!(
        select("ab\ncd", 0..5, BOLD),
        Some(result("**ab**\n**cd**", 2..11))
    );
}
