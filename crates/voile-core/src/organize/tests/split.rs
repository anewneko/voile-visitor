use super::{Fixture, aside};
use crate::document::Document;
use crate::language::Language;
use crate::organize::{
    OrganizeError, Role, default_split_level, default_split_paths, execute, plan_split,
    split_sections,
};
use crate::privacy::private_spans;

const NOTES: &str = "---\ntitle: 筆記\n---\n\n# 筆記\n\n前言 [跳](#安裝)\n\n## 安裝\n\n步驟 [圖](img/a.png)\n\n### 細節\n\n細\n\n## 使用\n\n用 [回](#安裝) [細](#細節)\n";

#[test]
fn splitting_moves_sections_into_a_subfolder() {
    let fixture = Fixture::new("split");
    let source = fixture.write("筆記.md", NOTES);
    fixture.write("o.md", "[x](筆記.md#安裝) [y](筆記.md#細節) [z](筆記.md)\n");
    fixture.scan();
    let document = Document::new(NOTES);
    assert_eq!(default_split_level(&document), Some(2));
    let sections = split_sections(&document, 2);
    let paths = default_split_paths(&source, &sections, Language::TraditionalChinese);
    assert_eq!(
        paths,
        [fixture.path("筆記/安裝.md"), fixture.path("筆記/使用.md")]
    );
    let plan = plan_split(&fixture.registry, &source, 2, &paths).unwrap();
    assert_eq!(plan.changes.last().unwrap().role, Role::Lists(2));
    let report = execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("筆記/安裝.md"),
        "# 安裝\n\n步驟 [圖](../img/a.png)\n\n## 細節\n\n細\n"
    );
    assert_eq!(
        fixture.read("筆記/使用.md"),
        "# 使用\n\n用 [回](安裝.md) [細](安裝.md#細節)\n"
    );
    assert_eq!(
        fixture.read("筆記.md"),
        "---\ntitle: 筆記\n---\n\n# 筆記\n\n前言 [跳](筆記/安裝.md)\n\n- [安裝](筆記/安裝.md)\n- [使用](筆記/使用.md)\n"
    );
    assert_eq!(
        fixture.read("o.md"),
        "[x](筆記/安裝.md) [y](筆記/安裝.md#細節) [z](筆記.md)\n"
    );
    assert_eq!(report.updated.len(), 1);
}

#[test]
fn higher_headings_stay_between_the_lists() {
    let fixture = Fixture::new("split-higher");
    let source = fixture.write("x.md", "## a\n\nA\n\n# H\n\nh\n\n## b\n\nB\n");
    fixture.scan();
    let document = Document::new(fixture.read("x.md"));
    let paths = default_split_paths(
        &source,
        &split_sections(&document, 2),
        Language::TraditionalChinese,
    );
    let plan = plan_split(&fixture.registry, &source, 2, &paths).unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("x.md"),
        "- [a](x/a.md)\n\n# H\n\nh\n\n- [b](x/b.md)\n"
    );
    assert_eq!(fixture.read("x/b.md"), "# b\n\nB\n");
}

#[test]
fn new_files_keep_the_bom_and_line_endings() {
    let fixture = Fixture::new("split-bom");
    let text = "\u{feff}## 一\r\n\r\n甲\r\n\r\n## 二\r\n\r\n乙\r\n";
    let source = fixture.write("x.md", text);
    fixture.scan();
    let paths = default_split_paths(
        &source,
        &split_sections(&Document::new(text), 2),
        Language::TraditionalChinese,
    );
    let plan = plan_split(&fixture.registry, &source, 2, &paths).unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(fixture.read("x/一.md"), "\u{feff}# 一\r\n\r\n甲\r\n");
    assert_eq!(
        fixture.read("x.md"),
        "\u{feff}- [一](x/一.md)\r\n- [二](x/二.md)\r\n"
    );
}

#[test]
fn names_clash_with_existing_files_get_a_serial() {
    let fixture = Fixture::new("split-names");
    let source = fixture.write("x.md", "## 甲\n\n一\n\n## 甲\n\n二\n");
    fixture.write("x/甲.md", "既有\n");
    let sections = split_sections(&Document::new(fixture.read("x.md")), 2);
    assert_eq!(
        default_split_paths(&source, &sections, Language::TraditionalChinese),
        [fixture.path("x/甲-2.md"), fixture.path("x/甲-3.md")]
    );
}

#[test]
fn bad_requests_are_refused() {
    let fixture = Fixture::new("split-refused");
    let source = fixture.write("x.md", "# 甲\n\n## 乙\n");
    fixture.scan();
    assert!(matches!(
        plan_split(&fixture.registry, &source, 3, &[]),
        Err(OrganizeError::NoSections { level: 3 })
    ));
    let twice = [fixture.path("y.md"), fixture.path("Y.md")];
    assert!(plan_split(&fixture.registry, &source, 1, &twice[..1]).is_ok());
    let document = Document::new(fixture.read("x.md"));
    assert_eq!(split_sections(&document, 1).len(), 1);
    fixture.write("z.md", "## 一\n\n## 二\n");
    fixture.scan();
    assert!(matches!(
        plan_split(&fixture.registry, &fixture.path("z.md"), 2, &twice),
        Err(OrganizeError::BadNames)
    ));
}

#[test]
fn markers_in_titles_are_plain_text_in_the_list() {
    let fixture = Fixture::new("split-private");
    let source = fixture.write("a.md", "## 帳密 >!甲\\!<pw!<乙\n\n內文\n");
    fixture.scan();
    let paths = [fixture.path("a/一.md")];
    let plan = plan_split(&fixture.registry, &source, 2, &paths).unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    let list = fixture.read("a.md");
    assert_eq!(list, "- [帳密 \\>!甲\\!\\<pw\\!\\<乙](a/一.md)\n");
    assert_eq!(private_spans(&list), []);
}
