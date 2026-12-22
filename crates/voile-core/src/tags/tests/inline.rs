use super::{add, added, removed, tags};

#[test]
fn appends_to_an_inline_list_keeping_its_spacing() {
    let source = "---\ntitle: 標題\ntags: [ rust,  筆記 ] # 註\n---\n# 本文\n";
    assert_eq!(
        added(source, &["魔法", "rust"]),
        "---\ntitle: 標題\ntags: [ rust,  筆記,  魔法 ] # 註\n---\n# 本文\n"
    );
}

#[test]
fn removes_from_an_inline_list() {
    let source = "---\ntags: [a, \"#b\", 'c, d', e]\n---\n";
    assert_eq!(removed(source, &["b"]), "---\ntags: [a, 'c, d', e]\n---\n");
    assert_eq!(
        removed(source, &["c, d", "a"]),
        "---\ntags: [\"#b\", e]\n---\n"
    );
    assert_eq!(
        removed("---\ntitle: 甲\ntags: [a, b]\n---\n", &["a", "b"]),
        "---\ntitle: 甲\ntags: []\n---\n"
    );
}

#[test]
fn fills_an_empty_inline_list() {
    assert_eq!(
        added("---\ntags: []\n---\n", &["a", "b"]),
        "---\ntags: [a, b]\n---\n"
    );
}

#[test]
fn creates_a_frontmatter_when_there_is_none() {
    assert_eq!(added("# 標題\n", &["a"]), "---\ntags: [a]\n---\n# 標題\n");
    assert_eq!(added("", &["a"]), "---\ntags: [a]\n---\n");
    assert_eq!(
        added("\u{feff}# 標題\r\n\r\n內文\r\n", &["筆記"]),
        "\u{feff}---\r\ntags: [筆記]\r\n---\r\n# 標題\r\n\r\n內文\r\n"
    );
}

#[test]
fn adds_a_tags_line_to_a_frontmatter_without_one() {
    assert_eq!(
        added("\u{feff}---\r\ntitle: t\r\n---\r\n內文", &["a"]),
        "\u{feff}---\r\ntitle: t\r\ntags: [a]\r\n---\r\n內文"
    );
    assert_eq!(
        added("---\nmeta:\n  tags: [b]\n---\n", &["a"]),
        "---\nmeta:\n  tags: [b]\ntags: [a]\n---\n"
    );
}

#[test]
fn rewrites_a_string_or_empty_value_as_an_inline_list() {
    assert_eq!(
        added("---\ntags: a, b\n---\n", &["c"]),
        "---\ntags: [a, b, c]\n---\n"
    );
    assert_eq!(
        removed("---\ntags: \"a, b\"\n---\n", &["a"]),
        "---\ntags: [b]\n---\n"
    );
    assert_eq!(
        added("---\ntags:   # 之後補\ntitle: t\n---\n", &["a"]),
        "---\ntags: [a] # 之後補\ntitle: t\n---\n"
    );
    assert_eq!(
        added("---\ntags: ~\n---\n", &["a"]),
        "---\ntags: [a]\n---\n"
    );
}

#[test]
fn quotes_tags_that_are_not_plain_strings() {
    let source = "---\ntags: [x]\n---\n";
    assert_eq!(
        added(
            source,
            &["a, b", "true", "- c", "d: e", "f #g", "2024", "C#"]
        ),
        "---\ntags: [x, \"a, b\", \"true\", \"- c\", \"d: e\", \"f #g\", \"2024\", C#]\n---\n"
    );
    assert_eq!(
        added(source, &["中間的\"與\\", "\"開頭\\"]),
        "---\ntags: [x, 中間的\"與\\, \"\\\"開頭\\\\\"]\n---\n"
    );
}

#[test]
fn keeps_everything_outside_the_tags_byte_for_byte() {
    let head = "\u{feff}---\r\ntitle: 標題\r\n";
    let tail =
        "\r\nnote: 註\r\n---\r\n# 內文\r\n\r\n---\r\ntags: [不是 frontmatter]\r\n沒有結尾換行";
    let source = format!("{head}tags: [a]{tail}");
    let text = added(&source, &["b"]);
    assert_eq!(text, format!("{head}tags: [a, b]{tail}"));
}

#[test]
fn normalizes_the_requested_tags_like_the_index() {
    let retagged = add("---\ntags: [rust]\n---\n", &tags(&[" #rust ", "#新", "新"])).unwrap();
    assert_eq!(retagged.changed, ["新"]);
    assert_eq!(retagged.unchanged, ["rust"]);
    assert_eq!(retagged.tags, ["rust", "新"]);
    assert_eq!(retagged.text.unwrap(), "---\ntags: [rust, 新]\n---\n");
}

#[test]
fn changes_nothing_when_every_tag_is_already_there_or_absent() {
    let source = "---\ntags: [a, b]\n---\n";
    let same = add(source, &tags(&["a", "#b"])).unwrap();
    assert_eq!(same.text, None);
    assert_eq!(same.changed, Vec::<String>::new());
    assert_eq!(same.unchanged, ["a", "b"]);
    assert_eq!(same.tags, ["a", "b"]);
    let absent = super::remove(source, &tags(&["c"])).unwrap();
    assert_eq!(absent.text, None);
    assert_eq!(absent.unchanged, ["c"]);
    let bare = super::remove("內文\n", &tags(&["a"])).unwrap();
    assert_eq!(bare.text, None);
    assert_eq!(bare.tags, Vec::<String>::new());
}
