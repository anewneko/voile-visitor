use std::collections::HashSet;

use super::{SAMPLES, assert_partition};
use crate::document::{Block, BlockKind, Document, SourceRange};

const SNIPPETS: &[&str] = &[
    "",
    "\n",
    "\n\n",
    "\r\n\r\n",
    "文字",
    "前\n\n後",
    "```",
    "```\n碼\n```",
    "    縮排",
    "- 項目",
    "  - 巢狀",
    "1. 有序",
    "> 引言",
    "# 標題",
    "===",
    "---",
    "| a | b |\n|---|---|",
    "<div>",
    "[x]: /x",
    "[^1]: 註",
    "\u{feff}",
    "+++\na = 1\n+++",
];

fn shape(blocks: &[Block]) -> Vec<(BlockKind, SourceRange, Option<&str>)> {
    blocks
        .iter()
        .map(|block| (block.kind(), block.range(), block.heading_text()))
        .collect()
}

fn assert_matches_fresh_parse(document: &Document) {
    let fresh = Document::new(document.source());
    assert_eq!(
        shape(document.blocks()),
        shape(fresh.blocks()),
        "{:?}",
        document.source()
    );
    let unique: HashSet<_> = document.blocks().iter().map(Block::id).collect();
    assert_eq!(unique.len(), document.blocks().len());
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound.max(1)
    }

    fn boundary(&mut self, text: &str) -> usize {
        let mut offset = self.next(text.len() + 1);
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }
}

#[test]
fn replacing_any_block_with_any_snippet_matches_fresh_parse() {
    for source in SAMPLES {
        let original = Document::new(*source);
        for block in original.blocks() {
            for snippet in SNIPPETS {
                let mut document = original.clone();
                document.replace_block(block.id(), snippet).unwrap();
                assert_partition(&document);
                assert_matches_fresh_parse(&document);
            }
        }
    }
}

#[test]
fn random_range_edits_keep_outside_bytes_and_match_fresh_parse() {
    let mut random = Lcg(0x5eed);
    for source in SAMPLES {
        let mut document = Document::new(*source);
        for _ in 0..200 {
            let before = document.source().to_owned();
            let a = random.boundary(&before);
            let b = random.boundary(&before);
            let range = SourceRange::new(a, b);
            let snippet = SNIPPETS[random.next(SNIPPETS.len())];
            let inserted = document.replace_range(range, snippet).unwrap();
            let after = document.source();
            assert_eq!(&after[..range.start], &before[..range.start]);
            assert_eq!(&after[inserted.end..], &before[range.end..]);
            assert_partition(&document);
            assert_matches_fresh_parse(&document);
        }
    }
}
