use crate::editor::inline::state::{Action, Inline};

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
fn typing_merges_into_one_undo_step_and_redo_replays_it() {
    let mut inline = Inline::at(BOLD, 6);
    for c in ["一", "二", "三"] {
        inline.perform(Action::Insert(c.to_owned()));
    }
    assert_eq!(inline.source(), "a**粗一二三**b");
    inline.perform(Action::Undo);
    assert_eq!(inline.source(), BOLD);
    assert_eq!(inline.cursor(), 6);
    inline.perform(Action::Redo);
    assert_eq!(inline.source(), "a**粗一二三**b");
}

#[test]
fn moving_the_cursor_seals_the_typing_step() {
    let mut inline = Inline::at(BOLD, 0);
    inline.perform(Action::Insert("x".to_owned()));
    inline.perform(Action::Right {
        select: false,
        word: false,
    });
    inline.perform(Action::Insert("y".to_owned()));
    inline.perform(Action::Undo);
    assert_eq!(inline.source(), "xa**粗**b");
}

#[test]
fn ime_commit_inserts_once_and_is_its_own_undo_step() {
    let mut inline = Inline::at(BOLD, 6);
    inline.perform(Action::Insert("x".to_owned()));
    inline.perform(Action::Preedit("ㄊㄞˊ".to_owned(), None));
    inline.perform(Action::Preedit("台".to_owned(), None));
    assert_eq!(inline.source(), "a**粗x**b");
    inline.perform(Action::Preedit(String::new(), None));
    inline.perform(Action::Commit("台".to_owned()));
    assert_eq!(inline.source(), "a**粗x台**b");
    assert!(!inline.is_composing());
    inline.perform(Action::Undo);
    assert_eq!(inline.source(), "a**粗x**b");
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
