mod edit;
mod fuzz;
mod identity;
mod indent;
mod split;
mod task;
mod values;

use super::{Block, BlockKind, Document};

const BOM: char = '\u{feff}';

pub(super) const SAMPLES: &[&str] = &[
    "# 標題\n\n第一段中文。\n第二行  \n硬換行後。\n\n- 清單一\n- 清單二\n  - 巢狀\n\n```rust\nfn main() {\n\n    let x = 1;\n}\n```\n\n| 欄 | 值 |\n|----|----|\n| 甲 | 1 |\n\n> 引言\n>\n> 第二段\n",
    "# CRLF 標題\r\n\r\n段落一\r\n段落續行\r\n\r\n1. 一\r\n2. 二\r\n",
    "結尾沒有換行的段落",
    "\u{feff}# 有 BOM\n\n內容\n",
    "混合換行\r\n第二行\n第三行\r\n\r\n下一段\n",
    "段落\n\n[ref]: https://example.com\n\n參考 [連結][ref]\n\n---\n\n<div>\nhtml 區塊\n</div>\n",
    "\t縮排程式碼\n\t第二行\n\n後續段落\n\n\n\n",
    "- [ ] 待辦\n- [x] 完成\n\n腳註[^1]\n\n[^1]: 腳註內容\n",
    "---\ntitle: 標題\ntags: [a, b]\n---\n\n# 內文\n",
    "+++\ntitle = \"toml\"\n+++\r\n段落\r\n",
    "",
    "\n\n   \n",
    "  縮排段落\n    \n\n- 清單\n\n  清單內第二段\n\n      清單內程式碼\n\n後續\n",
    "> 引言\n延續行\n\n> - 引言中的清單\n>   - 巢狀\n\n***\n___\n",
    "標題\n===\n\n副標\n---\n\n~~~\n程式碼\n\n\n更多\n~~~\n",
    "<!-- 註解 -->\n\n[a]: /a\n[b]: /b \"標題\"\n\n[c]: /c\n",
    "| a |\n|---|\n| 1 |\n段落緊接表格\n",
    "1. 一\n   1. 一之一\n      - 深層\n2. 二\n\n\n3. 三\n",
    "段落\n\n   - 清單\n\n      程式碼\n\n    縮排程式碼\n\n  [a]: /a\n   段落\n",
];

pub(super) fn kinds(document: &Document) -> Vec<BlockKind> {
    document.blocks().iter().map(Block::kind).collect()
}

pub(super) fn texts(document: &Document) -> Vec<&str> {
    document
        .blocks()
        .iter()
        .map(|block| &document.source()[block.range().to_range()])
        .collect()
}

fn is_blank(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
}

pub(super) fn assert_partition(document: &Document) {
    let source = document.source();
    let mut cursor = if source.starts_with(BOM) {
        BOM.len_utf8()
    } else {
        0
    };
    for block in document.blocks() {
        let range = block.range();
        assert!(range.start >= cursor, "區塊重疊或順序錯誤：{range:?}");
        assert!(range.start < range.end, "空區塊：{range:?}");
        assert!(source.is_char_boundary(range.start) && source.is_char_boundary(range.end));
        let gap = &source[cursor..range.start];
        assert!(is_blank(gap), "區塊之間有未涵蓋的內容：{gap:?}");
        let text = &source[range.to_range()];
        assert!(!text.ends_with(['\n', '\r']), "區塊含結尾換行：{text:?}");
        assert!(!text.starts_with(['\n', '\r']), "區塊含開頭換行：{text:?}");
        cursor = range.end;
    }
    assert!(is_blank(&source[cursor..]), "結尾有未涵蓋的內容");
}

#[test]
fn every_sample_is_partitioned_into_blocks() {
    for source in SAMPLES {
        let document = Document::new(*source);
        assert_eq!(document.source().as_bytes(), source.as_bytes());
        assert_partition(&document);
    }
}

#[test]
fn blank_documents_have_no_blocks() {
    assert_eq!(Document::new("").blocks(), []);
    assert_eq!(Document::new("\n\r\n  \t\n").blocks(), []);
    assert_eq!(Document::new("\u{feff}").blocks(), []);
}
