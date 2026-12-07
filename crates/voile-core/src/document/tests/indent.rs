use super::{SAMPLES, assert_partition, kinds, texts};
use crate::document::{BlockKind, Document, SourceRange};

const INDENTED: &[&str] = &[
    "段落\n\n    第一行\n\n    第三行\n\n後續\n",
    "\t縮排程式碼\n\t第二行\n",
    "段落\n\n  - 一\n    - 一之一\n  - 二\n\n後續\n",
    "   1. 一\n\n         清單內程式碼\n   2. 二\n",
    " 一個空白\n\n  兩個空白\n\n   三個空白\n",
    "  # 標題\n\n   > 引言\n  延續\n\n  ---\n",
    "  [a]: /a\n\n   [^1]: 腳註\n",
    "\u{feff}   段落\n",
    "段落\r\n\r\n      程式碼\r\n\r\n   - 清單\r\n",
    "段落\n   \n\t\n    程式碼\n",
];

#[test]
fn indented_code_block_includes_first_line_indent() {
    let document = Document::new(INDENTED[0]);
    assert_eq!(kinds(&document)[1], BlockKind::CodeBlock { fenced: false });
    assert_eq!(texts(&document)[1], "    第一行\n\n    第三行");

    let tabbed = Document::new(INDENTED[1]);
    assert_eq!(texts(&tabbed), ["\t縮排程式碼\n\t第二行"]);
}

#[test]
fn indented_lists_include_first_line_indent() {
    let nested = Document::new(INDENTED[2]);
    assert_eq!(kinds(&nested)[1], BlockKind::List { ordered: false });
    assert_eq!(texts(&nested)[1], "  - 一\n    - 一之一\n  - 二");

    let ordered = Document::new(INDENTED[3]);
    assert_eq!(
        texts(&ordered),
        ["   1. 一\n\n         清單內程式碼\n   2. 二"]
    );
}

#[test]
fn paragraphs_with_one_to_three_leading_spaces_include_them() {
    let document = Document::new(INDENTED[4]);
    assert_eq!(kinds(&document), [BlockKind::Paragraph; 3]);
    assert_eq!(texts(&document), [" 一個空白", "  兩個空白", "   三個空白"]);
}

#[test]
fn other_indented_blocks_include_first_line_indent() {
    let document = Document::new(INDENTED[5]);
    assert_eq!(texts(&document), ["  # 標題", "   > 引言\n  延續", "  ---"]);

    let definitions = Document::new(INDENTED[6]);
    assert_eq!(
        kinds(&definitions),
        [BlockKind::LinkDefinitions, BlockKind::FootnoteDefinition]
    );
    assert_eq!(texts(&definitions), ["  [a]: /a", "   [^1]: 腳註"]);
}

#[test]
fn indent_after_bom_starts_after_bom() {
    let document = Document::new(INDENTED[7]);
    assert_eq!(texts(&document), ["   段落"]);
    assert_eq!(document.blocks()[0].range().start, 3);
}

#[test]
fn indent_with_crlf_and_blank_lines_before_block() {
    let crlf = Document::new(INDENTED[8]);
    assert_eq!(texts(&crlf), ["段落", "      程式碼", "   - 清單"]);

    let blank_lines = Document::new(INDENTED[9]);
    assert_eq!(texts(&blank_lines), ["段落", "    程式碼"]);
}

#[test]
fn indented_blocks_do_not_overlap_and_keep_bytes() {
    for source in INDENTED {
        let document = Document::new(*source);
        assert_eq!(document.source(), *source);
        assert_partition(&document);
    }
}

#[test]
fn every_block_parsed_alone_has_the_same_kind() {
    for source in SAMPLES.iter().chain(INDENTED) {
        let document = Document::new(*source);
        for (text, kind) in texts(&document).into_iter().zip(kinds(&document)) {
            let alone = Document::new(text);
            assert_eq!(kinds(&alone), [kind], "{text:?} 取自 {source:?}");
            assert_eq!(texts(&alone), [text]);
        }
    }
}

#[test]
fn block_at_and_blocks_touching_cover_the_indent() {
    let document = Document::new(INDENTED[0]);
    let code = &document.blocks()[1];
    let line_start = INDENTED[0].find("    第一行").unwrap();
    assert_eq!(code.range().start, line_start);
    assert_eq!(document.block_at(line_start), Some(code));
    assert_eq!(document.block_at(line_start + 2), Some(code));
    assert_eq!(document.block_at(line_start - 1), None);
    let indent = SourceRange::new(line_start, line_start + 4);
    assert_eq!(document.blocks_touching(indent), std::slice::from_ref(code));
    let blank_line = SourceRange::new(line_start - 1, line_start - 1);
    assert_eq!(document.blocks_touching(blank_line), []);
}
