use super::Fixture;
use crate::document::Document;
use crate::graph::{BrokenReason, backlinks, broken_links, check};

fn relatives(fixture: &Fixture, target: &str) -> Vec<(String, usize)> {
    backlinks(&fixture.registry, &fixture.path(target))
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|backlink| (backlink.document.relative, backlink.count))
        .collect()
}

#[test]
fn backlinks_list_documents_linking_here() {
    let fixture = Fixture::new("backlinks");
    fixture.write("b.md", "# 乙\n\n[自己](#乙) [自己](b.md)\n");
    fixture.write(
        "a.md",
        "---\ntitle: 甲\n---\n[乙](b.md) 又 [乙節](./b.md#乙)\n",
    );
    fixture.write("sub/c.md", "[根](/b.md) [編碼](../%62.md)\n");
    fixture.write("sub/d.md", "[外部](https://e.com/b.md) [程式](`b.md`)\n");
    fixture.write("e.md", "![圖](b.md)\n");
    fixture.scan();
    assert_eq!(
        relatives(&fixture, "b.md"),
        [("a.md".to_owned(), 2), ("sub/c.md".to_owned(), 2)]
    );
    let found = backlinks(&fixture.registry, &fixture.path("b.md"))
        .unwrap()
        .unwrap();
    assert_eq!(found[0].document.title.as_deref(), Some("甲"));
    assert_eq!(found[0].document.path, fixture.path("a.md"));
    let source = fixture.read("a.md");
    assert!(source[found[0].first..].starts_with("[乙](b.md)"));
    assert_eq!(relatives(&fixture, "a.md"), []);
}

#[test]
fn backlinks_follow_index_updates() {
    let fixture = Fixture::new("backlinks-update");
    fixture.write("b.md", "# 乙\n");
    fixture.write("a.md", "[乙](b.md)\n");
    fixture.scan();
    assert_eq!(relatives(&fixture, "b.md").len(), 1);
    fixture.write("a.md", "沒有連結了，內容變長一點\n");
    fixture.scan();
    assert_eq!(relatives(&fixture, "b.md"), []);
}

#[test]
fn documents_outside_libraries_have_no_backlinks() {
    let fixture = Fixture::new("backlinks-outside");
    let outside = std::env::temp_dir().join("voile-graph-not-a-library.md");
    assert_eq!(backlinks(&fixture.registry, &outside).unwrap(), None);
}

#[test]
fn broken_links_report_missing_files_and_anchors() {
    let fixture = Fixture::new("broken");
    fixture.write("b.md", "# 第一節\n\n## Getting Started\n");
    fixture.write("pic.png", "not really");
    fixture.write(".hidden/h.md", "# 隱藏\n");
    fixture.write(
        "a.md",
        "# 本文\n\n[好](b.md#第一節) [寬鬆](b.md#Getting%20Started) [壞錨](b.md#沒有)\n\
         [不存在](missing.md) [圖檔](pic.png) [隱藏](.hidden/h.md#任意)\n\
         [本頁](#本文) [本頁壞](#無)\n\n[壞定義]: gone.md\n",
    );
    fixture.write(
        "sub/c.md",
        "[根壞](/nope.md) [根好](/b.md) [外](../../outside.md)\n",
    );
    fixture.scan();
    let broken = broken_links(&fixture.registry, &fixture.entry).unwrap();
    let summary: Vec<(&str, &str, BrokenReason)> = broken
        .iter()
        .map(|link| (link.relative.as_str(), link.dest.as_str(), link.reason))
        .collect();
    assert_eq!(
        summary,
        [
            ("a.md", "b.md#沒有", BrokenReason::Anchor),
            ("a.md", "missing.md", BrokenReason::Missing),
            ("a.md", "#無", BrokenReason::Anchor),
            ("a.md", "gone.md", BrokenReason::Missing),
            ("sub/c.md", "/nope.md", BrokenReason::Missing),
        ]
    );
    assert_eq!(broken[0].source, fixture.path("a.md"));
    assert_eq!(broken[0].title.as_deref(), Some("本文"));
    assert_eq!(broken[4].title, None);
}

#[test]
fn check_uses_the_current_text_of_the_document() {
    let fixture = Fixture::new("check");
    fixture.write("b.md", "# 乙\n");
    let path = fixture.write("a.md", "# 舊標題\n");
    fixture.scan();
    let document = Document::new("# 新標題\n\n[a](#新標題) [b](#舊標題) [c](b.md#乙) [d](c.md)\n");
    let broken = check(&document, &path, &fixture.registry).unwrap();
    let dests: Vec<&str> = broken.iter().map(|link| link.dest.as_str()).collect();
    assert_eq!(dests, ["#舊標題", "c.md"]);
    assert_eq!(broken[0].title.as_deref(), Some("新標題"));
    let text = document.source();
    assert!(text[broken[1].start..].starts_with("[d](c.md)"));
}

#[test]
fn check_outside_libraries_reports_nothing() {
    let fixture = Fixture::new("check-outside");
    let outside = std::env::temp_dir().join("voile-graph-outside.md");
    let document = Document::new("[a](missing.md)\n");
    assert_eq!(check(&document, &outside, &fixture.registry).unwrap(), []);
}
