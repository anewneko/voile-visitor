use super::{added, removed};
use crate::tags::set_archived;

fn archived(source: &str) -> String {
    set_archived(source, true).unwrap().unwrap()
}

fn unarchived(source: &str) -> String {
    set_archived(source, false).unwrap().unwrap()
}

#[test]
fn archiving_then_unarchiving_restores_a_document_without_frontmatter() {
    for source in [
        "# 標題\n本文\n",
        "",
        "沒有結尾換行",
        "\u{feff}# 標題\r\n本文\r\n",
        "\n\n# 前面有空行\n",
    ] {
        assert_eq!(unarchived(&archived(source)), source);
    }
}

#[test]
fn tagging_then_untagging_restores_a_document_without_frontmatter() {
    for source in ["# 標題\n", "", "\u{feff}本文\r\n"] {
        let tagged = added(source, &["a", "b"]);
        assert_eq!(removed(&removed(&tagged, &["a"]), &["b"]), source);
        assert_eq!(removed(&tagged, &["a", "b"]), source);
    }
}

#[test]
fn archive_and_tags_together_still_round_trip() {
    let source = "# 標題\n";
    let both = added(&archived(source), &["a"]);
    assert_eq!(both, "---\narchived: true\ntags: [a]\n---\n# 標題\n");
    assert_eq!(unarchived(&removed(&both, &["a"])), source);
    assert_eq!(removed(&unarchived(&both), &["a"]), source);
}

#[test]
fn unarchiving_drops_a_frontmatter_left_with_only_blank_lines_or_empty_tags() {
    assert_eq!(unarchived("---\narchived: true\n\n---\n本文\n"), "本文\n");
    assert_eq!(unarchived("---\ntags: []\narchived: true\n---\n"), "");
    assert_eq!(
        unarchived("---\r\narchived: true\r\ntags:\r\n---\r\n本文"),
        "本文"
    );
}

#[test]
fn removing_block_list_tags_drops_the_emptied_frontmatter() {
    assert_eq!(
        removed("---\ntags:\n  - a\n  - b\n---\n本文\n", &["a", "b"]),
        "本文\n"
    );
}

#[test]
fn frontmatter_with_anything_else_is_kept() {
    assert_eq!(
        unarchived("---\narchived: true\n# 註解\n---\n"),
        "---\n# 註解\n---\n"
    );
    assert_eq!(
        unarchived("---\narchived: true\ntitle: 甲\n---\n"),
        "---\ntitle: 甲\n---\n"
    );
    assert_eq!(
        removed("---\ntags: [a] # 註解\n---\n", &["a"]),
        "---\ntags: [] # 註解\n---\n"
    );
    assert_eq!(
        removed("---\narchived: true\ntags: [a]\n---\n", &["a"]),
        "---\narchived: true\ntags: []\n---\n"
    );
}

#[test]
fn archiving_after_a_round_trip_does_not_stack_frontmatter() {
    let source = "# 標題\n";
    let again = archived(&unarchived(&archived(source)));
    assert_eq!(again, "---\narchived: true\n---\n# 標題\n");
    assert_eq!(
        added(&removed(&added(source, &["a"]), &["a"]), &["a"]),
        "---\ntags: [a]\n---\n# 標題\n"
    );
}
