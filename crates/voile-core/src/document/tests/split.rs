use super::{assert_partition, kinds, texts};
use crate::document::{BlockKind, Document};

#[test]
fn splits_headings_in_atx_and_setext_style() {
    let document = Document::new("# 一級\n\n### 三級 ###\n\n標題\n===\n\n副標\n---\n");
    assert_eq!(
        kinds(&document),
        [1, 3, 1, 2].map(|level| BlockKind::Heading { level })
    );
    assert_eq!(
        texts(&document),
        ["# 一級", "### 三級 ###", "標題\n===", "副標\n---"]
    );
}

#[test]
fn heading_text_strips_markup() {
    let document =
        Document::new("## **粗體** 與 `code` 和 [連結](a.md)\n\n多行\n標題\n===\n\n段落\n");
    let headings: Vec<_> = document
        .blocks()
        .iter()
        .map(|block| block.heading_text())
        .collect();
    assert_eq!(
        headings,
        [Some("粗體 與 code 和 連結"), Some("多行 標題"), None]
    );
}

#[test]
fn splits_paragraphs_separated_by_blank_lines() {
    let document = Document::new("第一段\n續行\n\n\n第二段  \n硬換行\n");
    assert_eq!(kinds(&document), [BlockKind::Paragraph; 2]);
    assert_eq!(texts(&document), ["第一段\n續行", "第二段  \n硬換行"]);
}

#[test]
fn nested_list_is_one_block_including_loose_items() {
    let source = "- 一\n  - 一之一\n    1. 深層\n\n  一的第二段\n\n      一的程式碼\n- 二\n\n\n- 三\n\n後續\n";
    let document = Document::new(source);
    assert_eq!(
        kinds(&document),
        [BlockKind::List { ordered: false }, BlockKind::Paragraph]
    );
    assert_eq!(
        texts(&document)[0],
        "- 一\n  - 一之一\n    1. 深層\n\n  一的第二段\n\n      一的程式碼\n- 二\n\n\n- 三"
    );
}

#[test]
fn distinguishes_ordered_lists_and_task_lists() {
    let document = Document::new("1. 一\n2. 二\n\n- [ ] 待辦\n- [x] 完成\n");
    assert_eq!(
        kinds(&document),
        [
            BlockKind::List { ordered: true },
            BlockKind::List { ordered: false }
        ]
    );
}

#[test]
fn block_quote_keeps_nested_content_and_lazy_lines() {
    let document =
        Document::new("> 引言\n延續行\n>\n> - 清單\n>   - 巢狀\n>\n> ```\n> 程式\n> ```\n\n段落\n");
    assert_eq!(
        kinds(&document),
        [BlockKind::BlockQuote, BlockKind::Paragraph]
    );
    assert_eq!(
        texts(&document)[0],
        "> 引言\n延續行\n>\n> - 清單\n>   - 巢狀\n>\n> ```\n> 程式\n> ```"
    );
}

#[test]
fn fenced_code_block_keeps_inner_blank_lines() {
    let source =
        "```rust\nfn main() {\n\n\n    let x = 1;\n}\n```\n\n~~~\n# 不是標題\n\n- 不是清單\n~~~\n";
    let document = Document::new(source);
    assert_eq!(kinds(&document), [BlockKind::CodeBlock { fenced: true }; 2]);
    assert_eq!(
        texts(&document),
        [
            "```rust\nfn main() {\n\n\n    let x = 1;\n}\n```",
            "~~~\n# 不是標題\n\n- 不是清單\n~~~"
        ]
    );
}

#[test]
fn unclosed_fence_runs_to_end_of_document() {
    let document = Document::new("段落\n\n```\n程式碼\n\n# 仍是程式碼\n");
    assert_eq!(
        kinds(&document),
        [BlockKind::Paragraph, BlockKind::CodeBlock { fenced: true }]
    );
    assert_eq!(texts(&document)[1], "```\n程式碼\n\n# 仍是程式碼");
}

#[test]
fn indented_code_block_keeps_inner_blank_lines() {
    let document = Document::new("段落\n\n    第一行\n\n    第三行\n\n後續\n");
    assert_eq!(
        kinds(&document),
        [
            BlockKind::Paragraph,
            BlockKind::CodeBlock { fenced: false },
            BlockKind::Paragraph
        ]
    );
    assert_eq!(texts(&document)[1], "    第一行\n\n    第三行");
}

#[test]
fn splits_tables() {
    let document = Document::new("| 欄 | 值 |\n|:---|---:|\n| 甲 | 1 |\n| 乙 | 2 |\n\n段落\n");
    assert_eq!(kinds(&document), [BlockKind::Table, BlockKind::Paragraph]);
    assert_eq!(
        texts(&document)[0],
        "| 欄 | 值 |\n|:---|---:|\n| 甲 | 1 |\n| 乙 | 2 |"
    );
}

#[test]
fn splits_thematic_breaks() {
    let document = Document::new("段落\n\n---\n***\n\n_ _ _\n");
    assert_eq!(
        kinds(&document),
        [
            BlockKind::Paragraph,
            BlockKind::ThematicBreak,
            BlockKind::ThematicBreak,
            BlockKind::ThematicBreak
        ]
    );
    assert_eq!(texts(&document)[1..], ["---", "***", "_ _ _"]);
}

#[test]
fn recognizes_yaml_and_toml_frontmatter_at_start() {
    let yaml = Document::new("---\ntitle: 標題\n\ntags: [a]\n---\n# 內文\n");
    assert_eq!(
        kinds(&yaml),
        [BlockKind::Frontmatter, BlockKind::Heading { level: 1 }]
    );
    assert_eq!(texts(&yaml)[0], "---\ntitle: 標題\n\ntags: [a]\n---");

    let toml = Document::new("\u{feff}+++\r\ntitle = \"t\"\r\n+++\r\n\r\n段落\r\n");
    assert_eq!(kinds(&toml), [BlockKind::Frontmatter, BlockKind::Paragraph]);
    assert_eq!(texts(&toml)[0], "+++\r\ntitle = \"t\"\r\n+++");
}

#[test]
fn frontmatter_pattern_after_start_is_ordinary_markdown() {
    let document = Document::new("段落\n\n---\ntitle: x\n---\n");
    assert_eq!(
        kinds(&document),
        [
            BlockKind::Paragraph,
            BlockKind::ThematicBreak,
            BlockKind::Heading { level: 2 }
        ]
    );
}

#[test]
fn unclosed_frontmatter_is_not_frontmatter() {
    let document = Document::new("---\ntitle: x\n\n段落\n");
    assert_eq!(kinds(&document)[0], BlockKind::ThematicBreak);
}

#[test]
fn splits_html_footnotes_and_link_definitions() {
    let source = "<div>\n\nhtml\n</div>\n\n<!-- 註解 -->\n\n腳註[^1]\n\n[^1]: 腳註內容\n    續行\n\n[a]: /a\n[b]: /b \"標題\"\n\n  [c]: /c\n";
    let document = Document::new(source);
    assert_partition(&document);
    assert_eq!(
        kinds(&document),
        [
            BlockKind::Html,
            BlockKind::Paragraph,
            BlockKind::Html,
            BlockKind::Html,
            BlockKind::Paragraph,
            BlockKind::FootnoteDefinition,
            BlockKind::LinkDefinitions,
            BlockKind::LinkDefinitions
        ]
    );
    assert_eq!(
        texts(&document)[5..],
        [
            "[^1]: 腳註內容\n    續行",
            "[a]: /a\n[b]: /b \"標題\"",
            "  [c]: /c"
        ]
    );
}

#[test]
fn bom_is_outside_every_block() {
    let document = Document::new("\u{feff}# 標題\n");
    assert_eq!(texts(&document), ["# 標題"]);
    assert_eq!(document.blocks()[0].range().start, 3);
}

#[test]
fn crlf_line_breaks_stay_inside_blocks_but_not_at_their_end() {
    let document = Document::new("# 標題\r\n\r\n第一行\r\n第二行\r\n\r\n- 一\r\n- 二\r\n");
    assert_eq!(
        texts(&document),
        ["# 標題", "第一行\r\n第二行", "- 一\r\n- 二"]
    );
}

#[test]
fn block_at_finds_block_by_offset() {
    let document = Document::new("# 標題\n\n段落文字\n");
    let heading = &document.blocks()[0];
    let paragraph = &document.blocks()[1];
    assert_eq!(document.block_at(0), Some(heading));
    assert_eq!(document.block_at(heading.range().end), Some(heading));
    assert_eq!(document.block_at(heading.range().end + 1), None);
    assert_eq!(
        document.block_at(paragraph.range().start + 3),
        Some(paragraph)
    );
    assert_eq!(document.block_at(document.source().len()), None);
}
