use super::{SAMPLES, assert_partition, kinds, texts};
use crate::document::{Block, BlockKind, Document, DocumentError, SourceRange};

#[test]
fn replacing_each_block_with_its_own_text_keeps_source_identical() {
    for source in SAMPLES {
        let mut document = Document::new(*source);
        let ids: Vec<_> = document.blocks().iter().map(Block::id).collect();
        for id in ids {
            let text = document.block_text(id).unwrap().to_owned();
            document.replace_block(id, &text).unwrap();
        }
        assert_eq!(document.source().as_bytes(), source.as_bytes());
    }
}

#[test]
fn replacing_one_block_leaves_other_bytes_untouched() {
    for source in SAMPLES {
        let original = Document::new(*source);
        for (index, block) in original.blocks().iter().enumerate() {
            let mut document = original.clone();
            let range = block.range();
            let inserted = document
                .replace_block(block.id(), "改寫，\n新內容")
                .unwrap();
            let edited = document.source();
            assert_eq!(&edited[..range.start], &source[..range.start]);
            assert_eq!(&edited[inserted.end..], &source[range.end..]);
            assert_eq!(&edited[inserted.to_range()], "改寫，\n新內容");
            assert_partition(&document);
            let others_before = &texts(&original)[..index];
            assert_eq!(&texts(&document)[..index], others_before);
        }
    }
}

#[test]
fn replacing_a_paragraph_with_two_paragraphs_splits_the_block() {
    let mut document = Document::new("# 標題\n\n原段落\n\n結尾\n");
    let id = document.blocks()[1].id();
    document.replace_block(id, "前半\n\n後半").unwrap();
    assert_eq!(document.source(), "# 標題\n\n前半\n\n後半\n\n結尾\n");
    assert_eq!(texts(&document), ["# 標題", "前半", "後半", "結尾"]);
}

#[test]
fn replacing_a_paragraph_with_heading_and_list_splits_by_kind() {
    let mut document = Document::new("段落\n");
    let id = document.blocks()[0].id();
    document.replace_block(id, "## 新標題\n- 一\n- 二").unwrap();
    assert_eq!(
        kinds(&document),
        [
            BlockKind::Heading { level: 2 },
            BlockKind::List { ordered: false }
        ]
    );
}

#[test]
fn removing_blank_line_between_paragraphs_merges_them() {
    let mut document = Document::new("第一段\n\n第二段\n\n第三段\n");
    let first = document.blocks()[0].range();
    let second = document.blocks()[1].range();
    document
        .replace_range(SourceRange::new(first.end, second.start), "\n")
        .unwrap();
    assert_eq!(document.source(), "第一段\n第二段\n\n第三段\n");
    assert_eq!(texts(&document), ["第一段\n第二段", "第三段"]);
}

#[test]
fn appending_list_item_merges_with_following_list() {
    let mut document = Document::new("- 一\n\n段落\n\n- 三\n");
    let id = document.blocks()[1].id();
    document.replace_block(id, "- 二").unwrap();
    assert_eq!(kinds(&document), [BlockKind::List { ordered: false }]);
    assert_eq!(texts(&document), ["- 一\n\n- 二\n\n- 三"]);
}

#[test]
fn opening_a_fence_swallows_following_blocks_and_closing_it_restores_them() {
    let mut document = Document::new("段落\n\n# 標題\n\n- 清單\n");
    let id = document.blocks()[0].id();
    document.replace_block(id, "```").unwrap();
    assert_eq!(kinds(&document), [BlockKind::CodeBlock { fenced: true }]);
    assert_eq!(texts(&document), ["```\n\n# 標題\n\n- 清單"]);

    let id = document.blocks()[0].id();
    let text = document.block_text(id).unwrap().replace("```\n", "段落\n");
    document.replace_block(id, &text).unwrap();
    assert_eq!(document.source(), "段落\n\n# 標題\n\n- 清單\n");
    assert_eq!(
        kinds(&document),
        [
            BlockKind::Paragraph,
            BlockKind::Heading { level: 1 },
            BlockKind::List { ordered: false }
        ]
    );
}

#[test]
fn underline_turns_previous_paragraph_into_setext_heading() {
    let mut document = Document::new("標題\n\n段落\n");
    let first = document.blocks()[0].range();
    document
        .replace_range(SourceRange::new(first.end, first.end), "\n===")
        .unwrap();
    assert_eq!(
        kinds(&document),
        [BlockKind::Heading { level: 1 }, BlockKind::Paragraph]
    );
}

#[test]
fn emptying_a_block_removes_it() {
    let mut document = Document::new("一\n\n二\n\n三\n");
    let id = document.blocks()[1].id();
    let inserted = document.replace_block(id, "").unwrap();
    assert!(inserted.is_empty());
    assert_eq!(document.source(), "一\n\n\n\n三\n");
    assert_eq!(texts(&document), ["一", "三"]);
    assert!(document.block(id).is_none());
}

#[test]
fn replacing_in_crlf_document_keeps_existing_crlf() {
    let mut document = Document::new("一\r\n\r\n二\r\n\r\n三\r\n");
    let id = document.blocks()[1].id();
    let text = document.line_ending().normalize("二\n續行");
    document.replace_block(id, &text).unwrap();
    assert_eq!(document.source(), "一\r\n\r\n二\r\n續行\r\n\r\n三\r\n");
}

#[test]
fn invalid_ranges_are_rejected_without_change() {
    let mut document = Document::new("中文\n");
    let before = document.clone();
    for (start, end) in [(1, 3), (0, 99), (99, 99)] {
        let result = document.replace_range(SourceRange { start, end }, "x");
        assert!(matches!(result, Err(DocumentError::InvalidRange { .. })));
    }
    let reversed = document.replace_range(SourceRange { start: 3, end: 0 }, "x");
    assert!(matches!(reversed, Err(DocumentError::InvalidRange { .. })));
    assert_eq!(document.source(), before.source());
    assert_eq!(document.blocks(), before.blocks());
}

#[test]
fn unknown_block_is_rejected() {
    let mut document = Document::new("一\n\n二\n");
    let id = document.blocks()[0].id();
    document.replace_block(id, "").unwrap();
    assert!(matches!(
        document.replace_block(id, "x"),
        Err(DocumentError::UnknownBlock(missing)) if missing == id
    ));
}

#[test]
fn blocks_touching_returns_blocks_around_an_edit() {
    let mut document = Document::new("一\n\n二\n\n三\n");
    let id = document.blocks()[1].id();
    let inserted = document.replace_block(id, "甲\n\n乙").unwrap();
    let touched: Vec<_> = document
        .blocks_touching(inserted)
        .iter()
        .map(|block| &document.source()[block.range().to_range()])
        .collect();
    assert_eq!(touched, ["甲", "乙"]);
    assert_eq!(document.blocks_touching(SourceRange::new(3, 3)).len(), 1);
}
