use crate::document::Document;
use crate::link::{Anchor, AnchorGenerator, anchors, find_anchor, slug};

#[test]
fn slug_follows_github_rules() {
    let cases = [
        ("Hello World", "hello-world"),
        ("安裝步驟", "安裝步驟"),
        ("第 1 章：開始！", "第-1-章開始"),
        ("C++ & Rust", "c--rust"),
        ("API_v2.0 (beta)", "api_v20-beta"),
        ("a  b", "a--b"),
        ("🚀 Launch", "-launch"),
        ("Ünïcödé", "ünïcödé"),
        ("（附錄）Ａ「一」", "附錄ａ一"),
        ("日本語のテキスト", "日本語のテキスト"),
        ("e\u{301}t\u{e9}", "e\u{301}t\u{e9}"),
        ("snake_case-and-kebab", "snake_case-and-kebab"),
        ("", ""),
    ];
    for (text, expected) in cases {
        assert_eq!(slug(text), expected, "{text:?}");
    }
}

#[test]
fn duplicate_headings_get_numbered_suffixes() {
    let mut generator = AnchorGenerator::new();
    let names: Vec<String> = ["標題", "標題", "Intro", "標題", "intro"]
        .iter()
        .map(|text| generator.next(text))
        .collect();
    assert_eq!(names, ["標題", "標題-1", "intro", "標題-2", "intro-1"]);
}

#[test]
fn suffix_skips_anchors_already_taken_by_other_headings() {
    let mut generator = AnchorGenerator::new();
    let names: Vec<String> = ["a", "a-1", "a", "", ""]
        .iter()
        .map(|text| generator.next(text))
        .collect();
    assert_eq!(names, ["a", "a-1", "a-2", "", "-1"]);
}

#[test]
fn anchors_follow_document_order_with_block_positions() {
    let document = Document::new(
        "# 簡介\n\n段落\n\n## **粗體** 與 `code`\n\n設定\n===\n\n- 清單\n\n## 簡介\n",
    );
    assert_eq!(
        anchors(&document),
        [
            Anchor {
                block: 0,
                name: "簡介".to_owned(),
            },
            Anchor {
                block: 2,
                name: "粗體-與-code".to_owned(),
            },
            Anchor {
                block: 3,
                name: "設定".to_owned(),
            },
            Anchor {
                block: 5,
                name: "簡介-1".to_owned(),
            },
        ]
    );
}

#[test]
fn find_anchor_matches_exact_names_first() {
    let document = Document::new("# 簡介\n\n## Installation Guide\n\n## 簡介\n\n## 安裝 步驟\n");
    assert_eq!(find_anchor(&document, "簡介"), Some(0));
    assert_eq!(find_anchor(&document, "簡介-1"), Some(2));
    assert_eq!(find_anchor(&document, "installation-guide"), Some(1));
    assert_eq!(find_anchor(&document, "安裝-步驟"), Some(3));
}

#[test]
fn find_anchor_accepts_heading_text_written_loosely() {
    let document = Document::new("## Installation Guide\n\n## 安裝 步驟！\n");
    assert_eq!(find_anchor(&document, "Installation Guide"), Some(0));
    assert_eq!(find_anchor(&document, "安裝 步驟"), Some(1));
    assert_eq!(find_anchor(&document, "不存在"), None);
    assert_eq!(find_anchor(&Document::new("沒有標題\n"), "a"), None);
}
