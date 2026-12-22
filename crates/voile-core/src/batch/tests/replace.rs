use super::super::{Excerpt, ReplaceError, find_matches, replace_text};

fn replaced(source: &str, find: &str, with: &str) -> String {
    replace_text(source, find, with).unwrap().unwrap().0
}

#[test]
fn replaces_every_exact_match_and_counts_them() {
    let result = replace_text("貓與貓，Cat 與 cat\n", "貓", "狗").unwrap();
    assert_eq!(result, Some(("狗與狗，Cat 與 cat\n".to_owned(), 2)));
}

#[test]
fn is_case_sensitive_and_ignores_regex_syntax() {
    assert_eq!(replaced("Cat cat CAT\n", "cat", "dog"), "Cat dog CAT\n");
    assert_eq!(replaced("a.b axb\n", "a.b", "c"), "c axb\n");
}

#[test]
fn matches_do_not_overlap() {
    assert_eq!(replaced("aaaa\n", "aa", "b"), "bb\n");
    assert_eq!(replaced("aaa\n", "aa", "b"), "ba\n");
}

#[test]
fn leaves_frontmatter_untouched() {
    let source = "---\ntitle: 貓\ntags: [貓]\n---\n# 貓\n";
    assert_eq!(
        replaced(source, "貓", "狗"),
        "---\ntitle: 貓\ntags: [貓]\n---\n# 狗\n"
    );
}

#[test]
fn only_frontmatter_matches_means_no_change() {
    let source = "---\ntitle: 貓\n---\n# 狗\n";
    assert_eq!(replace_text(source, "貓", "狗").unwrap(), None);
    assert_eq!(find_matches(source, "貓"), Vec::new());
}

#[test]
fn preserves_crlf_line_endings() {
    let source = "---\r\ntags: [a]\r\n---\r\n甲乙\r\n\r\n乙丙\r\n";
    assert_eq!(
        replaced(source, "乙", "丁丁"),
        "---\r\ntags: [a]\r\n---\r\n甲丁丁\r\n\r\n丁丁丙\r\n"
    );
}

#[test]
fn preserves_bom_with_or_without_frontmatter() {
    assert_eq!(replaced("\u{feff}甲乙\n", "甲", "丙"), "\u{feff}丙乙\n");
    assert_eq!(
        replaced("\u{feff}---\ntitle: 甲\n---\n甲\n", "甲", "丙"),
        "\u{feff}---\ntitle: 甲\n---\n丙\n"
    );
}

#[test]
fn keeps_missing_final_newline() {
    assert_eq!(replaced("甲乙", "乙", "丙"), "甲丙");
}

#[test]
fn no_match_or_same_text_means_no_change() {
    assert_eq!(replace_text("甲\n", "乙", "丙").unwrap(), None);
    assert_eq!(replace_text("甲\n", "甲", "甲").unwrap(), None);
}

#[test]
fn rejects_empty_find_and_line_breaks() {
    assert_eq!(replace_text("甲\n", "", "乙"), Err(ReplaceError::EmptyFind));
    assert_eq!(
        replace_text("甲\n", "甲\n", "乙"),
        Err(ReplaceError::LineBreak)
    );
    assert_eq!(
        replace_text("甲\n", "甲", "乙\r"),
        Err(ReplaceError::LineBreak)
    );
}

#[test]
fn replacement_may_be_empty() {
    assert_eq!(replaced("甲（刪）乙\n", "（刪）", ""), "甲乙\n");
}

#[test]
fn excerpt_shows_context_on_the_same_line() {
    let source = "第一行\n前面的字 目標 後面的字\n下一行\n";
    let found = find_matches(source, "目標");
    assert_eq!(found.len(), 1);
    let preview = super::super::replace::excerpt(source, found[0]);
    assert_eq!(
        preview,
        Excerpt {
            before: "前面的字 ".to_owned(),
            found: "目標".to_owned(),
            after: " 後面的字".to_owned(),
        }
    );
}

#[test]
fn long_excerpt_is_cut_with_ellipsis() {
    let long = "字".repeat(40);
    let source = format!("{long}目標{long}\n");
    let found = find_matches(&source, "目標");
    let preview = super::super::replace::excerpt(&source, found[0]);
    assert_eq!(preview.before, format!("…{}", "字".repeat(24)));
    assert_eq!(preview.after, format!("{}…", "字".repeat(24)));
}
