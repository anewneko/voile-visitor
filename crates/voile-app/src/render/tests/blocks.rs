use super::{only_node, page, text_of};
use crate::render::font::Face;
use crate::render::model::{Alignment, ListItem, Node};

#[test]
fn headings_keep_levels_one_to_six_and_use_the_heading_face() {
    let source = "# 一\n\n## 二\n\n### 三\n\n#### 四\n\n##### 五\n\n###### 六\n\n標題\n===\n";
    let page = page(source);
    let levels: Vec<u8> = (0..page.len())
        .map(|index| match &page.nodes(index)[0] {
            Node::Heading { level, text } => {
                assert!(text.iter().all(|run| run.face == Face::Heading));
                *level
            }
            other => panic!("應為標題：{other:?}"),
        })
        .collect();
    assert_eq!(levels, [1, 2, 3, 4, 5, 6, 1]);
}

#[test]
fn nested_lists_keep_structure_and_ordered_start() {
    let node = only_node("3. 第一\n4. 第二\n   - 巢狀\n     - 更深\n");
    let Node::List { start, items } = node else {
        panic!("應為清單");
    };
    assert_eq!(start, Some(3));
    assert_eq!(items.len(), 2);
    let Node::List {
        start: inner_start,
        items: inner,
    } = &items[1].body[1]
    else {
        panic!("第二項應含巢狀清單：{:?}", items[1].body);
    };
    assert_eq!(*inner_start, None);
    assert!(matches!(&inner[0].body[1], Node::List { .. }));
    assert_eq!(items[0].body[0].plain_text(), "第一");
}

#[test]
fn task_list_items_record_done_state() {
    let Node::List { items, .. } = only_node("- [x] 完成\n- [ ] 未完成\n- 一般項目\n")
    else {
        panic!("應為清單");
    };
    let tasks: Vec<Option<bool>> = items.iter().map(|item: &ListItem| item.task).collect();
    assert_eq!(tasks, [Some(true), Some(false), None]);
    assert_eq!(items[1].body[0].plain_text(), "未完成");
}

#[test]
fn block_quote_nests_and_thematic_break_renders_rule() {
    let Node::Quote(body) = only_node("> 外層\n>\n> > 內層\n") else {
        panic!("應為引言");
    };
    assert_eq!(body[0].plain_text(), "外層");
    assert!(matches!(&body[1], Node::Quote(inner) if inner[0].plain_text() == "內層"));
    assert_eq!(only_node("---"), Node::Rule);
    assert_eq!(only_node("***"), Node::Rule);
}

#[test]
fn table_keeps_alignment_header_and_cell_styles() {
    let Node::Table(table) =
        only_node("| 書名 | 作者 | 冊數 |\n|:--|:-:|--:|\n| **魔導書** | `code` | 1 |\n| 短 |\n")
    else {
        panic!("應為表格");
    };
    assert_eq!(
        table.alignments,
        [Alignment::Left, Alignment::Center, Alignment::Right]
    );
    let header: Vec<String> = table.header.iter().map(|cell| text_of(cell)).collect();
    assert_eq!(header, ["書名", "作者", "冊數"]);
    assert!(table.header[0].iter().all(|run| run.face == Face::Bold));
    assert_eq!(table.rows.len(), 2);
    assert_eq!(text_of(&table.rows[0][0]), "魔導書");
    assert!(table.rows[0][0].iter().all(|run| run.face == Face::Bold));
    assert_eq!(text_of(&table.rows[0][1]), "code");
    assert_eq!(table.rows[1].len(), 3);
}

#[test]
fn fenced_code_is_highlighted_and_splits_cjk_from_monospace() {
    let Node::Code(code) =
        only_node("```rust\nfn main() {\n    let 書 = \"中文\"; // 註解\n}\n```")
    else {
        panic!("應為程式碼區塊");
    };
    assert_eq!(code.language.as_deref(), Some("rust"));
    assert_eq!(code.text, "fn main() {\n    let 書 = \"中文\"; // 註解\n}");
    let covered: String = code
        .runs
        .iter()
        .map(|run| &code.text[run.range.clone()])
        .collect();
    assert_eq!(covered, code.text);
    let keyword = code
        .runs
        .iter()
        .find(|run| &code.text[run.range.clone()] == "fn");
    assert!(
        keyword.is_some_and(|run| run.color.is_some()),
        "fn 應有高亮顏色"
    );
    for run in &code.runs {
        let piece = &code.text[run.range.clone()];
        if piece.chars().any(crate::render::font::is_wide) {
            assert!(
                matches!(run.face, Face::Body | Face::Bold),
                "{piece:?} 應用正黑體"
            );
        } else {
            assert!(
                matches!(run.face, Face::Mono | Face::MonoBold | Face::MonoItalic),
                "{piece:?} 應用等寬字型"
            );
        }
    }
}

#[test]
fn code_without_language_is_not_colored_and_crlf_is_normalized() {
    let Node::Code(code) = only_node("```\r\nplain 中文\r\n```\r\n") else {
        panic!("應為程式碼區塊");
    };
    assert_eq!(code.text, "plain 中文");
    assert!(code.runs.iter().all(|run| run.color.is_none()));
    let Node::Code(indented) = only_node("    indented\n\n    code\n") else {
        panic!("縮排式也是程式碼區塊");
    };
    assert_eq!(indented.text, "indented\n\ncode");
}

#[test]
fn indented_first_lines_render_like_the_whole_document() {
    let page = page("段落\n\n    indented\n    code\n\n   - 清單\n        - 巢狀\n");
    assert!(matches!(&page.nodes(1)[0], Node::Code(code) if code.text == "indented\ncode"));
    let Node::List { items, .. } = &page.nodes(2)[0] else {
        panic!("應為清單：{:?}", page.nodes(2));
    };
    assert!(
        matches!(&items[0].body[1], Node::List { .. }),
        "{:?}",
        items[0].body
    );
}

#[test]
fn unknown_language_falls_back_without_failing() {
    let Node::Code(code) = only_node("```no-such-language\n文字\n```") else {
        panic!("應為程式碼區塊");
    };
    assert_eq!(code.text, "文字");
}

#[test]
fn frontmatter_link_definitions_and_html_render_as_raw_text() {
    let page = page("---\ntitle: 標題\n---\n\n[ref]: ./a.md\n\n<div>\nHTML\n</div>\n\n段落\n");
    let raw: Vec<String> = (0..3)
        .map(|index| match &page.nodes(index)[0] {
            Node::Raw(code) => code.text.clone(),
            other => panic!("第 {index} 個區塊應為原文：{other:?}"),
        })
        .collect();
    assert_eq!(
        raw,
        [
            "---\ntitle: 標題\n---",
            "[ref]: ./a.md",
            "<div>\nHTML\n</div>"
        ]
    );
    assert!(matches!(&page.nodes(3)[0], Node::Paragraph(_)));
}

#[test]
fn footnote_definitions_are_numbered_in_document_order() {
    let page = page("正文[^b]與[^a]。\n\n[^a]: 甲\n\n[^b]: 乙 **粗**\n");
    let numbers: Vec<usize> = (1..3)
        .map(|index| match &page.nodes(index)[0] {
            Node::Footnote { number, .. } => *number,
            other => panic!("應為腳註定義：{other:?}"),
        })
        .collect();
    assert_eq!(numbers, [1, 2]);
    assert_eq!(page.nodes(2)[0].plain_text(), "乙 粗");
}

#[test]
fn deeply_nested_quotes_are_flattened_without_overflow() {
    fn depth(nodes: &[Node]) -> usize {
        nodes
            .iter()
            .map(|node| match node {
                Node::Quote(body) => 1 + depth(body),
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }
    let source = format!("{} 最深處", ">".repeat(5000));
    let page = page(&source);
    let measured = depth(page.nodes(0));
    assert!(measured <= 20, "巢狀深度應有上限，實際 {measured}");
    assert!(page.nodes(0)[0].plain_text().contains("最深處"));
}
