use crate::document::{Document, SourceRange};
use crate::search::snippet::{Snippet, section};
use crate::search::{find_terms, terms};

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn terms_split_on_spaces_and_keep_quoted_phrases() {
    assert_eq!(terms("  書庫  索引 "), ["書庫", "索引"]);
    assert_eq!(terms("書庫　索引"), ["書庫", "索引"]);
    assert_eq!(terms("\"hello world\" 中文"), ["hello world", "中文"]);
    assert_eq!(terms("「完整 句子」後面"), ["完整 句子", "後面"]);
    assert_eq!(terms("Rust rust RUST"), ["Rust"]);
    assert_eq!(terms("\"未結束的引號"), ["未結束的引號"]);
    assert_eq!(terms("   ").len(), 0);
}

#[test]
fn find_terms_merges_overlaps_and_ignores_ascii_case() {
    let text = "Rust 與 rust，書庫書庫";
    let ranges = find_terms(text, &owned(&["RUST", "書庫"]));
    let found: Vec<&str> = ranges.iter().map(|range| &text[range.to_range()]).collect();
    assert_eq!(found, ["Rust", "rust", "書庫書庫"]);
    assert_eq!(find_terms("aaa", &owned(&["aa"])), [SourceRange::new(0, 2)]);
    assert_eq!(find_terms("Ä", &owned(&["ä"])).len(), 0);
    assert_eq!(find_terms("abc", &owned(&[""])).len(), 0);
}

#[test]
fn snippets_start_a_little_before_the_hit_on_the_same_line() {
    let body = format!("第一行\n{}命中的詞{}\n", "前".repeat(50), "後".repeat(200));
    let at = body.find("命中").unwrap();
    let snippet = Snippet::around(&body, at, &owned(&["命中"]));
    assert!(snippet.text.starts_with('…'));
    assert!(snippet.text.ends_with('…'));
    assert!(snippet.text.contains(&format!("{}命中", "前".repeat(30))));
    assert!(!snippet.text.contains("第一行"));
    assert_eq!(&snippet.text[snippet.marks[0].clone()], "命中");
}

#[test]
fn snippets_collapse_line_breaks_into_spaces() {
    let body = "甲乙\n\n  丙丁\r\n戊";
    let snippet = Snippet::around(body, 0, &owned(&["丙"]));
    assert_eq!(snippet.text, "甲乙 丙丁 戊");
    assert_eq!(&snippet.text[snippet.marks[0].clone()], "丙");
}

#[test]
fn the_section_is_the_chain_of_headings_above_the_hit() {
    let source = "前言\n\n# 一\n\n## 一之一\n\n### 細節\n\n## 一之二\n\n內文\n\n# 二\n";
    let document = Document::new(source);
    assert_eq!(section(&document, 0).len(), 0);
    assert_eq!(
        section(&document, source.find("內文").unwrap()),
        ["一", "一之二"]
    );
    assert_eq!(
        section(&document, source.find("細節").unwrap()),
        ["一", "一之一", "細節"]
    );
    assert_eq!(section(&document, source.len()), ["二"]);
}
