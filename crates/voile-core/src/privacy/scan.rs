use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::{CLOSE, CLOSE_SENTINEL, OPEN, OPEN_SENTINEL, PrivateSpan};

const BOM: &str = "\u{feff}";

pub(super) fn private_spans(text: &str) -> Vec<PrivateSpan> {
    let candidates = candidates(text);
    if candidates.is_empty() {
        return candidates;
    }
    let marked = substitute(text, &candidates);
    let body = usize::from(marked.starts_with(BOM)) * BOM.len();
    let places = text_places(&marked[body..], body);
    candidates
        .into_iter()
        .filter(|span| {
            let open = leaf_of(&places, span.open..span.open + OPEN.len());
            let close = leaf_of(&places, span.close..span.close + CLOSE.len());
            open.is_some() && open == close
        })
        .collect()
}

pub(super) fn substitute(text: &str, spans: &[PrivateSpan]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for span in spans {
        out.push_str(&text[at..span.open]);
        out.push(OPEN_SENTINEL);
        out.push_str(&text[span.open + OPEN.len()..span.close]);
        out.push(CLOSE_SENTINEL);
        at = span.close + CLOSE.len();
    }
    out.push_str(&text[at..]);
    out
}

fn candidates(text: &str) -> Vec<PrivateSpan> {
    let mut spans = Vec::new();
    if !text.contains(OPEN) {
        return spans;
    }
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        line_candidates(line, line_start, &mut spans);
        line_start += line.len();
    }
    spans
}

fn line_candidates(line: &str, offset: usize, out: &mut Vec<PrivateSpan>) {
    let mut from = 0;
    while let Some(open) = find_unescaped(line, OPEN, from) {
        let content_start = open + OPEN.len();
        let Some(close) = find_unescaped(line, CLOSE, content_start) else {
            return;
        };
        if !line[content_start..close].trim().is_empty() {
            out.push(PrivateSpan {
                open: offset + open,
                close: offset + close,
            });
        }
        from = close + CLOSE.len();
    }
}

fn find_unescaped(line: &str, marker: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = line.get(at..)?.find(marker) {
        let position = at + found;
        if !is_escaped(line, position) {
            return Some(position);
        }
        at = position + 1;
    }
    None
}

fn is_escaped(line: &str, position: usize) -> bool {
    let backslashes = line.as_bytes()[..position]
        .iter()
        .rev()
        .take_while(|byte| **byte == b'\\')
        .count();
    backslashes % 2 == 1
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
}

fn text_places(text: &str, offset: usize) -> Vec<(Range<usize>, usize)> {
    let mut places = Vec::new();
    let mut leaf = 0usize;
    let mut raw = 0usize;
    for (event, range) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Start(tag) if !is_inline(&tag) => {
                leaf += 1;
                raw += usize::from(is_raw(&tag));
            }
            Event::End(tag) if !is_inline_end(tag) => {
                leaf += 1;
                raw = raw.saturating_sub(usize::from(is_raw_end(tag)));
            }
            Event::Text(_) if raw == 0 => {
                places.push((range.start + offset..range.end + offset, leaf));
            }
            _ => {}
        }
    }
    places.sort_by_key(|(range, _)| range.start);
    places
}

fn leaf_of(places: &[(Range<usize>, usize)], wanted: Range<usize>) -> Option<usize> {
    let index = places.partition_point(|(range, _)| range.start <= wanted.start);
    let (range, leaf) = places.get(index.checked_sub(1)?)?;
    (range.start <= wanted.start && wanted.end <= range.end).then_some(*leaf)
}

fn is_inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Emphasis
            | Tag::Strong
            | Tag::Strikethrough
            | Tag::Superscript
            | Tag::Subscript
            | Tag::Link { .. }
            | Tag::Image { .. }
    )
}

fn is_inline_end(tag: TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::Link
            | TagEnd::Image
    )
}

fn is_raw(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::MetadataBlock(_)
    )
}

fn is_raw_end(tag: TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::CodeBlock | TagEnd::HtmlBlock | TagEnd::MetadataBlock(_)
    )
}
