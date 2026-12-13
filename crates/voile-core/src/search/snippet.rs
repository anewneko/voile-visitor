use std::ops::Range;

use super::find::find_terms;
use crate::document::{BlockKind, Document, SourceRange};

const BEFORE: usize = 30;
const LENGTH: usize = 120;
const ELLIPSIS: char = '…';

/// 結果的片段：命中處附近的一段原文（換行與連續空白合成一個空白），以及其中命中的位置。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snippet {
    /// 片段文字；前後被截掉時加上「…」。
    pub text: String,
    /// 命中的詞在 [`Snippet::text`] 中的位元組範圍，依位置排序、不重疊。
    pub marks: Vec<Range<usize>>,
}

impl Snippet {
    pub(crate) fn around(body: &str, at: usize, terms: &[String]) -> Self {
        let (start, cut) = start_of(body, at);
        let mut text = String::new();
        if cut {
            text.push(ELLIPSIS);
        }
        let mut taken = 0;
        let mut pending_space = false;
        let mut rest = body[start..].chars();
        for ch in rest.by_ref() {
            if ch.is_whitespace() {
                pending_space = !text.is_empty() && !text.ends_with(ELLIPSIS);
                continue;
            }
            if pending_space {
                text.push(' ');
                pending_space = false;
            }
            text.push(ch);
            taken += 1;
            if taken >= LENGTH {
                break;
            }
        }
        if rest.any(|ch| !ch.is_whitespace()) {
            text.push(ELLIPSIS);
        }
        let marks = find_terms(&text, terms)
            .into_iter()
            .map(SourceRange::to_range)
            .collect();
        Self { text, marks }
    }
}

fn start_of(body: &str, at: usize) -> (usize, bool) {
    let at = floor_boundary(body, at);
    let line_start = body[..at].rfind('\n').map_or(0, |index| index + 1);
    let mut start = at;
    for (count, (index, _)) in body[line_start..at].char_indices().rev().enumerate() {
        if count >= BEFORE {
            break;
        }
        start = line_start + index;
    }
    (start, start > line_start)
}

fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

pub(crate) fn section(document: &Document, at: usize) -> Vec<String> {
    let mut stack: Vec<(u8, String)> = Vec::new();
    for block in document.blocks() {
        if block.range().start > at {
            break;
        }
        if let (BlockKind::Heading { level }, Some(text)) = (block.kind(), block.heading_text()) {
            stack.retain(|(known, _)| *known < level);
            stack.push((level, text.to_owned()));
        }
    }
    stack.into_iter().map(|(_, text)| text).collect()
}

pub(crate) fn first_content(document: &Document) -> usize {
    document
        .blocks()
        .iter()
        .find(|block| block.kind() != BlockKind::Frontmatter)
        .map_or(0, |block| block.range().start)
}
