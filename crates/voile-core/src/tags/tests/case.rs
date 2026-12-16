use super::{added, removed, tags};
use crate::library::{Metadata, tag_key, tag_matches};
use crate::tags::add;

#[test]
fn tags_differing_only_in_case_are_the_same() {
    assert_eq!(tag_key("Rust"), tag_key("rust"));
    assert_eq!(
        Metadata::parse("---\ntags: [Rust, rust, 筆記]\n---\n").tags,
        ["Rust", "筆記"]
    );
    let result = add("---\ntags: [Rust]\n---\n", &tags(&["rust", "RUST"])).unwrap();
    assert_eq!(result.text, None);
    assert_eq!(result.unchanged, ["rust"]);
}

#[test]
fn removing_matches_any_case_and_keeps_the_rest() {
    assert_eq!(
        removed("---\ntags: [Rust, 筆記]\n---\n", &["rust"]),
        "---\ntags: [筆記]\n---\n"
    );
    assert_eq!(
        removed(
            "---\ntags:\n  - Rust\n  - rust\n  - a/b\n---\n",
            &["RUST", "a"]
        ),
        "---\ntags:\n  - a/b\n---\n"
    );
    assert_eq!(
        added("---\ntags: [a/b]\n---\n", &["a"]),
        "---\ntags: [a/b, a]\n---\n"
    );
}

#[test]
fn a_filter_matches_the_tag_and_its_children() {
    assert!(tag_matches("a", "a"));
    assert!(tag_matches("A/b", "a"));
    assert!(tag_matches("a/b/c", "A/B"));
    assert!(!tag_matches("a", "a/b"));
    assert!(!tag_matches("ab", "a"));
    assert!(!tag_matches("b/a", "a"));
}
