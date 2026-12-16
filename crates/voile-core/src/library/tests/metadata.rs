use crate::library::Metadata;

fn tags(source: &str) -> Vec<String> {
    Metadata::parse(source).tags
}

#[test]
fn reads_inline_and_block_tag_lists() {
    assert_eq!(
        tags("---\ntags: [rust, 筆記]\n---\n# 標題\n"),
        ["rust", "筆記"]
    );
    assert_eq!(
        tags("---\ntags:\n  - rust\n  - 筆記\n---\n"),
        ["rust", "筆記"]
    );
}

#[test]
fn reads_comma_separated_strings_and_scalars() {
    assert_eq!(tags("---\ntags: rust, 筆記\n---\n"), ["rust", "筆記"]);
    assert_eq!(tags("---\ntags: 2024\n---\n"), ["2024"]);
    assert_eq!(tags("---\ntags: [2024, true]\n---\n"), ["2024", "true"]);
}

#[test]
fn strips_hash_marks_blanks_and_duplicates() {
    assert_eq!(
        tags("---\ntags: ['#rust', ' rust ', '', 筆記, '#']\n---\n"),
        ["rust", "筆記"]
    );
}

#[test]
fn handles_crlf_and_bom() {
    let source = "\u{feff}---\r\ntitle: 文件\r\ntags: [a]\r\n---\r\n本文\r\n";
    let metadata = Metadata::parse(source);
    assert_eq!(metadata.title.as_deref(), Some("文件"));
    assert_eq!(metadata.tags, ["a"]);
}

#[test]
fn title_comes_from_frontmatter_then_first_level_one_heading() {
    let with_title = Metadata::parse("---\ntitle: 前言\n---\n# 標題\n");
    assert_eq!(with_title.title.as_deref(), Some("前言"));
    let heading = Metadata::parse("段落\n\n## 二級\n\n# 一級 *強調*\n\n# 第二個\n");
    assert_eq!(heading.title.as_deref(), Some("一級 強調"));
    assert_eq!(Metadata::parse("只有段落\n").title, None);
}

#[test]
fn invalid_or_missing_frontmatter_is_not_an_error() {
    assert_eq!(
        Metadata::parse("---\ntags: [unclosed\n---\n# 標題\n"),
        Metadata {
            title: Some("標題".to_owned()),
            tags: Vec::new(),
            archived: false,
        }
    );
    assert_eq!(Metadata::parse(""), Metadata::default());
    assert_eq!(Metadata::parse("---\n---\n").tags, Vec::<String>::new());
    assert_eq!(tags("---\n- a\n- b\n---\n"), Vec::<String>::new());
}

#[test]
fn toml_frontmatter_has_no_tags() {
    let metadata = Metadata::parse("+++\ntags = [\"a\"]\n+++\n# 標題\n");
    assert_eq!(metadata.tags, Vec::<String>::new());
    assert_eq!(metadata.title.as_deref(), Some("標題"));
}

#[test]
fn frontmatter_later_in_the_document_is_ordinary_text() {
    assert_eq!(
        tags("# 標題\n\n---\ntags: [a]\n---\n"),
        Vec::<String>::new()
    );
}

#[test]
fn archived_is_a_true_boolean_field() {
    let archived = |source: &str| Metadata::parse(source).archived;
    assert!(archived("---\narchived: true\n---\n"));
    assert!(archived(
        "\u{feff}---\r\ntags: [a]\r\narchived: True\r\n---\r\n"
    ));
    assert!(!archived("---\narchived: false\n---\n"));
    assert!(!archived("---\narchived: yes\n---\n"));
    assert!(!archived("---\narchived: [true]\n---\n"));
    assert!(!archived("---\ntags: [archived]\n---\n"));
    assert!(!archived("---\narchived: true\ntags: [unclosed\n---\n"));
    assert!(!archived("+++\narchived = true\n+++\n"));
    assert!(!archived("# 標題\n\n---\narchived: true\n---\n"));
}
