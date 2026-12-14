use super::{added, removed};

#[test]
fn appends_to_a_block_list_with_its_indent() {
    let source = "---\ntags:\n    - rust # 語言\n    - 筆記\ntitle: t\n---\n";
    assert_eq!(
        added(source, &["魔法"]),
        "---\ntags:\n    - rust # 語言\n    - 筆記\n    - 魔法\ntitle: t\n---\n"
    );
    let flush = "---\r\ntags:\r\n-   a\r\n---\r\n";
    assert_eq!(
        added(flush, &["b", "c d"]),
        "---\r\ntags:\r\n-   a\r\n-   b\r\n-   c d\r\n---\r\n"
    );
}

#[test]
fn removes_lines_from_a_block_list() {
    let source = "---\ntags:\n  - a\n  # 註解保留\n  - '#b'\n  - \"c\"\n\nnote: n\n---\n";
    assert_eq!(
        removed(source, &["b"]),
        "---\ntags:\n  - a\n  # 註解保留\n  - \"c\"\n\nnote: n\n---\n"
    );
    assert_eq!(
        removed(source, &["a", "c"]),
        "---\ntags:\n  # 註解保留\n  - '#b'\n\nnote: n\n---\n"
    );
    assert_eq!(
        removed(source, &["a", "b", "c"]),
        "---\ntags:\n  # 註解保留\n\nnote: n\n---\n"
    );
}

#[test]
fn removes_an_item_with_its_continuation_lines() {
    let source = "---\ntags:\n  - 很長的\n    標籤\n  - b\n---\n";
    assert_eq!(
        removed(source, &["很長的 標籤"]),
        "---\ntags:\n  - b\n---\n"
    );
    assert_eq!(
        added(source, &["c"]),
        "---\ntags:\n  - 很長的\n    標籤\n  - b\n  - c\n---\n"
    );
}

#[test]
fn rewrites_a_string_on_the_next_line_as_an_inline_list() {
    assert_eq!(
        added("---\ntags:\n  a, b\ntitle: t\n---\n", &["c"]),
        "---\ntags: [a, b, c]\ntitle: t\n---\n"
    );
}

#[test]
fn keeps_items_that_are_not_plain_tags() {
    let source = "---\ntags:\n  - [x, y]\n  - a\n---\n";
    assert_eq!(removed(source, &["a"]), "---\ntags:\n  - [x, y]\n---\n");
}
