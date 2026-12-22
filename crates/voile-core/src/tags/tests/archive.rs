use crate::library::Metadata;
use crate::tags::{TagError, set_archived};

fn archived(source: &str) -> String {
    let text = set_archived(source, true).unwrap().unwrap();
    assert!(Metadata::parse(&text).archived);
    text
}

fn restored(source: &str) -> String {
    let text = set_archived(source, false).unwrap().unwrap();
    assert!(!Metadata::parse(&text).archived);
    text
}

#[test]
fn archiving_adds_a_line_before_the_closing_fence() {
    assert_eq!(
        archived("---\ntitle: 甲\ntags: [a]\n---\n本文\n"),
        "---\ntitle: 甲\ntags: [a]\narchived: true\n---\n本文\n"
    );
}

#[test]
fn archiving_without_frontmatter_keeps_bom_and_crlf() {
    assert_eq!(
        archived("\u{feff}# 標題\r\n本文"),
        "\u{feff}---\r\narchived: true\r\n---\r\n# 標題\r\n本文"
    );
}

#[test]
fn archiving_replaces_a_false_value() {
    assert_eq!(
        archived("---\r\narchived: false  \r\ntitle: 甲\r\n---\r\n"),
        "---\r\narchived: true\r\ntitle: 甲\r\n---\r\n"
    );
}

#[test]
fn unarchiving_removes_the_line_only() {
    assert_eq!(
        restored("---\ntitle: 甲\narchived: true\ntags: [a]\n---\n本文\n"),
        "---\ntitle: 甲\ntags: [a]\n---\n本文\n"
    );
    assert_eq!(
        restored("\u{feff}---\r\narchived: true # 舊\r\ntitle: 甲\r\n---\r\n"),
        "\u{feff}---\r\ntitle: 甲\r\n---\r\n"
    );
}

#[test]
fn nothing_changes_when_already_in_that_state() {
    assert_eq!(set_archived("# 標題\n", false).unwrap(), None);
    assert_eq!(
        set_archived("---\narchived: true\n---\n", true).unwrap(),
        None
    );
    assert_eq!(
        set_archived("---\narchived: no\n---\n", false).unwrap(),
        None
    );
}

#[test]
fn unusual_frontmatter_is_refused() {
    let refused = |source: &str| set_archived(source, true).unwrap_err();
    assert!(matches!(
        refused("---\ntitle: [沒關\n---\n"),
        TagError::InvalidYaml { .. }
    ));
    assert!(matches!(
        refused("+++\ntitle = \"a\"\n+++\n"),
        TagError::Toml
    ));
    assert!(matches!(refused("---\n- a\n---\n"), TagError::NotAMapping));
    assert!(matches!(
        refused("---\narchived:\n  false\n---\n"),
        TagError::UnsupportedArchived { .. }
    ));
}
