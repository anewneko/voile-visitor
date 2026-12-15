use crate::document::Document;
use crate::graph::{Link, LinkKind, links};

fn all(text: &str) -> Vec<Link> {
    links(&Document::new(text))
}

fn dest_text<'a>(text: &'a str, link: &Link) -> &'a str {
    &text[link.dest_range.unwrap().to_range()]
}

#[test]
fn finds_inline_links_with_their_destination_ranges() {
    let text = "前文 [甲](a.md) 與 [乙](<my notes/b.md#節> \"標題\") 後文\n";
    let found = all(text);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].kind, LinkKind::Link);
    assert_eq!(found[0].dest, "a.md");
    assert_eq!(dest_text(text, &found[0]), "a.md");
    assert_eq!(&text[found[0].span.to_range()], "[甲](a.md)");
    assert!(!found[0].angled);
    assert_eq!(found[1].dest, "my notes/b.md#節");
    assert_eq!(dest_text(text, &found[1]), "my notes/b.md#節");
    assert!(found[1].angled);
}

#[test]
fn finds_images_definitions_and_nested_links_in_source_order() {
    let text = "[![圖](img/p.png)](b.md)\n\n[用][參考]\n\n[參考]: ./c.md \"t\"\n";
    let found = all(text);
    let kinds: Vec<LinkKind> = found.iter().map(|link| link.kind).collect();
    assert_eq!(
        kinds,
        [LinkKind::Link, LinkKind::Image, LinkKind::Definition]
    );
    assert_eq!(dest_text(text, &found[0]), "b.md");
    assert_eq!(dest_text(text, &found[1]), "img/p.png");
    assert_eq!(found[2].dest, "./c.md");
    assert_eq!(dest_text(text, &found[2]), "./c.md");
}

#[test]
fn skips_frontmatter_code_autolinks_and_empty_links() {
    let text = "---\nsee: [x](front.md)\n---\n`[a](code.md)`\n\n```\n[b](fence.md)\n```\n\n<https://example.com> [](  ) [c](real.md)\n";
    let found = all(text);
    assert_eq!(found.len(), 1);
    assert_eq!(dest_text(text, &found[0]), "real.md");
}

#[test]
fn handles_escapes_parentheses_and_crlf() {
    let text = "[a](b\\(1\\).md)\r\n[c](d(2).md)\r\n[e](\r\n  f.md)\r\n";
    let found = all(text);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].dest, "b(1).md");
    assert_eq!(dest_text(text, &found[0]), "b\\(1\\).md");
    assert_eq!(dest_text(text, &found[1]), "d(2).md");
    assert_eq!(dest_text(text, &found[2]), "f.md");
}

#[test]
fn offsets_account_for_bom_and_frontmatter() {
    let text = "\u{feff}---\ntitle: x\n---\n[a](b.md)\n";
    let found = all(text);
    assert_eq!(dest_text(text, &found[0]), "b.md");
    let text = "\u{feff}[a](b.md)";
    let found = all(text);
    assert_eq!(dest_text(text, &found[0]), "b.md");
}

#[test]
fn links_inside_containers_are_found() {
    let text = "> 引言 [a](q.md)\n\n- 清單 [b](l.md)\n\n| 表 |\n|---|\n| [c](t.md) |\n\n註[^1]\n\n[^1]: 腳註 [d](f.md)\n";
    let dests: Vec<String> = all(text).into_iter().map(|link| link.dest).collect();
    assert_eq!(dests, ["q.md", "l.md", "t.md", "f.md"]);
}

#[test]
fn entity_destinations_are_listed_without_a_rewritable_range() {
    let text = "[a](b&amp;c.md)\n";
    let found = all(text);
    assert_eq!(found[0].dest, "b&c.md");
    assert_eq!(found[0].dest_range, None);
}
