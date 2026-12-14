use crate::document::{Document, SourceRange};

fn mark_offsets(source: &str) -> Vec<usize> {
    source
        .match_indices('[')
        .map(|(open, _)| open + 1)
        .filter(|&offset| source.get(offset + 1..offset + 2) == Some("]"))
        .collect()
}

fn toggle(document: &mut Document, offset: usize) {
    let replacement = document.toggled_task_mark(offset).unwrap();
    document
        .replace_range(SourceRange::new(offset, offset + 1), replacement)
        .unwrap();
}

#[test]
fn an_unchecked_mark_becomes_x() {
    let document = Document::new("- [ ] 待辦\n");
    assert_eq!(document.toggled_task_mark(3), Some("x"));
}

#[test]
fn checked_marks_of_either_case_become_a_space() {
    let document = Document::new("- [x] 完成\n- [X] 大寫\n");
    assert_eq!(mark_offsets(document.source()), [3, 16]);
    assert_eq!(document.toggled_task_mark(3), Some(" "));
    assert_eq!(document.toggled_task_mark(16), Some(" "));
}

#[test]
fn toggling_twice_restores_the_source_byte_for_byte() {
    let source = "- [ ] 一\r\n- [x] 二\r\n";
    let mut document = Document::new(source);
    for offset in mark_offsets(source) {
        toggle(&mut document, offset);
        toggle(&mut document, offset);
    }
    assert_eq!(document.source().as_bytes(), source.as_bytes());
}

#[test]
fn toggling_changes_only_the_mark_and_keeps_crlf() {
    let source = "# 清單\r\n\r\n- [ ] 一\r\n- [x] 二\r\n";
    let mut document = Document::new(source);
    let offsets = mark_offsets(source);
    for &offset in &offsets {
        toggle(&mut document, offset);
    }
    let changed: Vec<usize> = source
        .bytes()
        .zip(document.source().bytes())
        .enumerate()
        .filter(|(_, (before, after))| before != after)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(changed, offsets);
    assert_eq!(document.source(), "# 清單\r\n\r\n- [x] 一\r\n- [ ] 二\r\n");
}

#[test]
fn marks_after_multibyte_text_use_byte_offsets() {
    let source = "> 引言：\n> - [ ] 中文項目\n>   - [x] 巢狀\n";
    let mut document = Document::new(source);
    let offsets = mark_offsets(source);
    assert_eq!(offsets.len(), 2);
    assert_eq!(document.toggled_task_mark(offsets[0]), Some("x"));
    assert_eq!(document.toggled_task_mark(offsets[1]), Some(" "));
    toggle(&mut document, offsets[1]);
    assert_eq!(
        document.source(),
        "> 引言：\n> - [ ] 中文項目\n>   - [ ] 巢狀\n"
    );
}

#[test]
fn a_multibyte_character_between_brackets_is_not_a_mark() {
    let document = Document::new("- [中] 項目\n");
    assert_eq!(document.toggled_task_mark(3), None);
    assert_eq!(document.toggled_task_mark(4), None);
    assert_eq!(document.toggled_task_mark(5), None);
}

#[test]
fn offsets_inside_a_multibyte_character_are_ignored() {
    let document = Document::new("中[ ]文\n");
    for offset in 0..document.source().len() + 2 {
        let expected = (offset == 4).then_some("x");
        assert_eq!(document.toggled_task_mark(offset), expected, "{offset}");
    }
}

#[test]
fn offsets_that_no_longer_point_at_a_mark_are_ignored() {
    let document = Document::new("- [ ] 待辦\n- [y] 其他\n- ( ) 括號\n[ \n");
    let source = document.source().to_owned();
    for offset in 0..source.len() + 2 {
        let expected = (offset == 3).then_some("x");
        assert_eq!(document.toggled_task_mark(offset), expected, "{offset}");
    }
}

#[test]
fn offsets_at_the_edges_of_the_document_are_ignored() {
    assert_eq!(Document::new("").toggled_task_mark(0), None);
    assert_eq!(Document::new(" ]").toggled_task_mark(0), None);
    assert_eq!(Document::new("[ ").toggled_task_mark(1), None);
    assert_eq!(Document::new("[ ]").toggled_task_mark(1), Some("x"));
    assert_eq!(Document::new("[ ]").toggled_task_mark(usize::MAX), None);
}
