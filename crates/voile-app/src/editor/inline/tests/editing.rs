use crate::editor::history::{Change, Kind};
use crate::editor::inline::state::{Action, Effect, Inline};

const BOLD: &str = "a**粗**b";

fn typed(source: &str, cursor: usize, text: &str) -> String {
    let mut inline = Inline::at(source, cursor);
    inline.perform(Action::Insert(text.to_owned()));
    inline.source().to_owned()
}

#[test]
fn typing_at_style_boundaries_follows_the_visible_markers() {
    assert_eq!(typed(BOLD, 1, "X"), "aX**粗**b");
    assert_eq!(typed(BOLD, 3, "X"), "a**X粗**b");
    assert_eq!(typed(BOLD, 6, "X"), "a**粗X**b");
    assert_eq!(typed(BOLD, 8, "X"), "a**粗**Xb");
}

#[test]
fn typing_only_changes_the_bytes_at_the_cursor() {
    let source = "前 **粗** 與 [連結](a.md) 後";
    let link_text = source.find("連結").unwrap() + "連".len();
    let result = typed(source, link_text, "的");
    assert_eq!(result, "前 **粗** 與 [連的結](a.md) 後");
}

#[test]
fn backspace_removes_visible_markers_and_drops_emptied_spans() {
    let mut inline = Inline::at(BOLD, 8);
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "a**粗*b");
    let mut inline = Inline::at(BOLD, 6);
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "ab");
}

#[test]
fn escapes_hide_their_backslash_until_touched() {
    let source = r"a\*b";
    assert_eq!(Inline::at(source, 0).display().text, "a*b");
    assert_eq!(Inline::at(source, 3).display().text, source);
    let mut inline = Inline::at(source, 4);
    inline.perform(Action::Left {
        select: false,
        word: false,
    });
    assert_eq!(inline.cursor(), 3);
}

#[test]
fn backspace_removes_an_entity_as_one_character() {
    let source = "a&amp;b";
    let mut inline = Inline::at(source, 6);
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "ab");
}

#[test]
fn deleting_a_selection_keeps_hidden_markers_of_partly_selected_spans() {
    let source = "前**粗體**後";
    let inside = "前**粗".len();
    let mut inline = Inline::selecting(source, inside, source.len());
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "前**粗**");
}

#[test]
fn deleting_all_visible_text_of_a_hidden_span_removes_its_markers() {
    let source = "前**粗體**後";
    let mut inline = Inline::selecting(source, "前**".len(), source.len());
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "前");
    let mut inline = Inline::selecting(source, 0, source.len());
    inline.perform(Action::Insert("新".to_owned()));
    assert_eq!(inline.source(), "新");
}

#[test]
fn edits_report_their_undo_kind() {
    let mut inline = Inline::at(BOLD, 6);
    let typed = inline.perform(Action::Insert("x".to_owned()));
    assert!(matches!(
        typed,
        Effect::Edited(Change {
            kind: Kind::Typing,
            ..
        })
    ));
    assert_eq!(
        inline.perform(Action::Preedit("ㄊㄞˊ".to_owned(), None)),
        Effect::None
    );
    assert_eq!(inline.source(), "a**粗x**b");
    let committed = inline.perform(Action::Commit("台".to_owned()));
    assert_eq!(inline.source(), "a**粗x台**b");
    assert!(!inline.is_composing());
    let Effect::Edited(change) = committed else {
        panic!("輸入法送出應修改原文");
    };
    assert_eq!((change.at, change.kind), (7, Kind::Other));
    let moved = inline.perform(Action::Right {
        select: false,
        word: false,
    });
    assert_eq!(moved, Effect::Moved);
}

#[test]
fn paste_inserts_markdown_that_is_parsed_again() {
    let mut inline = Inline::at("前後", 3);
    inline.perform(Action::Paste("**粗**\r\n".to_owned()));
    assert_eq!(inline.source(), "前**粗**\n後");
    assert_eq!(Inline::at(inline.source(), 0).display().text, "前粗\n後");
}

#[test]
fn copy_takes_the_source_markdown_of_the_selection() {
    let inline = Inline::selecting(BOLD, 0, BOLD.len());
    assert_eq!(inline.selected_source(), Some(BOLD));
}

#[test]
fn editing_inside_privacy_keeps_its_markers_until_it_is_empty() {
    let source = "前 >!pw!< 後";
    let open = source.find(">!").unwrap();
    assert_eq!(typed(source, open + 3, "X"), "前 >!pXw!< 後");
    assert_eq!(typed(source, open + 4, "X"), "前 >!pwX!< 後");
    let mut inline = Inline::selecting(source, open + 2, open + 4);
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "前  後");
    let mut inline = Inline::selecting(source, open + 3, source.len());
    inline.perform(Action::Backspace);
    assert_eq!(inline.source(), "前 >!p!<");
}
