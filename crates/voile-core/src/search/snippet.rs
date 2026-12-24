use std::ops::Range;

use super::find::{find_terms, merge};
use super::visible::{Wanted, visible};
use crate::document::{BlockKind, Document, SourceRange};

const BEFORE: usize = 30;
const LENGTH: usize = 120;
const ELLIPSIS: char = '…';

/// 結果的片段：命中處附近的一段文字（換行與連續空白合成一個空白），以及其中命中的位置。
///
/// [`super::search`] 的片段只有看得到的文字：標題、清單、表格、粗體、連結、防窺等標記都不含，程式碼與
/// HTML 照原樣。命中的字本身是標記，或第一個命中處在看不到的地方（連結網址、frontmatter……）時，
/// 那個標記照原文留著。[`super::search_concealed`] 的片段是遮蔽後的 Markdown 原文。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snippet {
    /// 片段文字；前後被截掉時加上「…」。
    pub text: String,
    /// 命中的詞在 [`Snippet::text`] 中的位元組範圍，依位置排序、不重疊。
    pub marks: Vec<Range<usize>>,
    /// 防窺的內容在 [`Snippet::text`] 中的位元組範圍，依位置排序；片段是原文時為空。
    pub private: Vec<Range<usize>>,
}

impl Snippet {
    pub(crate) fn plain(
        body: &str,
        at: usize,
        first: Option<SourceRange>,
        terms: &[String],
    ) -> Self {
        let at = floor_boundary(body, at);
        let wanted = Wanted {
            from: line_start(body, at),
            at,
            length: LENGTH + 1,
            first,
            terms,
        };
        let shown = visible(body, &wanted);
        let mut start = shown.glyphs.partition_point(|glyph| glyph.offset < at);
        start = start.saturating_sub(BEFORE);
        if shown
            .glyphs
            .get(start)
            .is_some_and(|glyph| glyph.text == ' ')
        {
            start += 1;
        }
        let glyphs = &shown.glyphs[start..];
        let mut text = String::new();
        if start > 0 {
            text.push(ELLIPSIS);
        }
        let mut places = Vec::with_capacity(LENGTH);
        let mut private: Vec<Range<usize>> = Vec::new();
        let mut taken = 0;
        for glyph in glyphs {
            if taken == LENGTH {
                break;
            }
            let place = text.len();
            text.push(glyph.text);
            places.push((glyph.offset, place));
            taken += usize::from(glyph.text != ' ');
            if glyph.private {
                match private.last_mut() {
                    Some(last) if last.end == place => last.end = text.len(),
                    _ => private.push(place..text.len()),
                }
            }
        }
        let end = text.len();
        if places.len() < glyphs.len() {
            text.push(ELLIPSIS);
        }
        let place_of = |offset: usize| {
            let index = places.partition_point(|(known, _)| *known < offset);
            places.get(index).map_or(end, |(_, place)| *place)
        };
        let mut marks = find_terms(&text, terms);
        marks.extend(
            shown
                .hits
                .iter()
                .map(|hit| SourceRange::new(place_of(hit.start), place_of(hit.end))),
        );
        marks.retain(|mark| mark.start < mark.end);
        let marks = merge(marks)
            .into_iter()
            .map(SourceRange::to_range)
            .collect();
        Self {
            text,
            marks,
            private,
        }
    }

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
        Self {
            text,
            marks,
            private: Vec::new(),
        }
    }
}

fn start_of(body: &str, at: usize) -> (usize, bool) {
    let at = floor_boundary(body, at);
    let line_start = line_start(body, at);
    let mut start = at;
    for (count, (index, _)) in body[line_start..at].char_indices().rev().enumerate() {
        if count >= BEFORE {
            break;
        }
        start = line_start + index;
    }
    (start, start > line_start)
}

fn line_start(body: &str, at: usize) -> usize {
    body[..at].rfind('\n').map_or(0, |index| index + 1)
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
