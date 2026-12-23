mod marker;

use super::{Style, TextEdit, apply_edits, has_style, toggle_style};
use crate::document::SourceRange;

fn toggled(text: &str, range: std::ops::Range<usize>, style: Style) -> Option<String> {
    toggle_style(text, &[SourceRange::from(range)], style).map(|edits| apply_edits(text, &edits))
}

fn range_of(text: &str, part: &str) -> std::ops::Range<usize> {
    let start = text.find(part).unwrap();
    start..start + part.len()
}

#[test]
fn applies_edits_in_position_order_and_skips_bad_ones() {
    let edits = [
        TextEdit {
            range: SourceRange::new(3, 3),
            text: "!".to_owned(),
        },
        TextEdit {
            range: SourceRange::new(0, 1),
            text: "A".to_owned(),
        },
        TextEdit {
            range: SourceRange::new(2, 9),
            text: "壞".to_owned(),
        },
    ];
    assert_eq!(apply_edits("abc", &edits), "Abc!");
}

#[test]
fn wraps_and_unwraps_bold() {
    let text = "一般 粗體 文字";
    let wrapped = toggled(text, range_of(text, "粗體"), Style::Strong).unwrap();
    assert_eq!(wrapped, "一般 **粗體** 文字");
    let inside = range_of(&wrapped, "粗");
    assert!(has_style(&wrapped, &[inside.clone().into()], Style::Strong));
    assert_eq!(toggled(&wrapped, inside, Style::Strong).unwrap(), text);
}

#[test]
fn wraps_and_unwraps_italic_inside_bold() {
    let text = "**甲乙丙**";
    let wrapped = toggled(text, range_of(text, "乙"), Style::Emphasis).unwrap();
    assert_eq!(wrapped, "**甲*乙*丙**");
    assert!(!has_style(
        text,
        &[range_of(text, "乙").into()],
        Style::Emphasis
    ));
    let unwrapped = toggled(&wrapped, range_of(&wrapped, "乙"), Style::Emphasis).unwrap();
    assert_eq!(unwrapped, text);
}

#[test]
fn bold_around_existing_bold_merges() {
    let text = "a **b** c";
    assert_eq!(
        toggled(text, 0..text.len(), Style::Strong).unwrap(),
        "**a b c**"
    );
}

#[test]
fn refuses_selections_that_cross_a_link_or_privacy() {
    let text = "前 [連結文字](a.md) 後";
    let start = text.find('前').unwrap();
    let end = text.find('結').unwrap();
    assert!(toggled(text, start..end, Style::Strong).is_none());
    let private = "甲 >!乙丙!< 丁";
    let end = private.find('乙').unwrap() + '乙'.len_utf8();
    assert!(toggled(private, 0..end, Style::Strong).is_none());
}

#[test]
fn whitespace_only_selection_does_nothing() {
    assert!(toggled("a   b", 1..4, Style::Strong).is_none());
}
