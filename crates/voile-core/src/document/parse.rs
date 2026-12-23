use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

use super::block::BlockKind;
use super::range::SourceRange;
use crate::privacy;

const BOM: &str = "\u{feff}";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ParsedBlock {
    pub(super) kind: BlockKind,
    pub(super) range: SourceRange,
    pub(super) heading_text: Option<String>,
}

impl ParsedBlock {
    fn new(kind: BlockKind, range: SourceRange) -> Self {
        let heading_text = matches!(kind, BlockKind::Heading { .. }).then(String::new);
        Self {
            kind,
            range,
            heading_text,
        }
    }
}

pub(crate) fn markdown_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
}

pub(super) fn parse_blocks(source: &str) -> Vec<ParsedBlock> {
    let body_start = bom_len(source);
    let content_start = content_start(source);
    let mut raw = Vec::new();
    if content_start > body_start {
        raw.push(ParsedBlock::new(
            BlockKind::Frontmatter,
            SourceRange::new(body_start, content_start),
        ));
    }
    let marked = privacy::mark_private(source);
    collect_top_level(source, &marked[content_start..], content_start, &mut raw);
    finalize(source, body_start, raw)
}

fn bom_len(source: &str) -> usize {
    if source.starts_with(BOM) {
        BOM.len()
    } else {
        0
    }
}

pub(crate) fn content_start(source: &str) -> usize {
    let start = bom_len(source);
    start + frontmatter_len(&source[start..]).unwrap_or(0)
}

fn frontmatter_len(body: &str) -> Option<usize> {
    if !body.starts_with("---") && !body.starts_with("+++") {
        return None;
    }
    let options = Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    match Parser::new_ext(body, options).into_offset_iter().next()? {
        (Event::Start(Tag::MetadataBlock(_)), range) if range.start == 0 => Some(range.end),
        _ => None,
    }
}

fn collect_top_level(source: &str, text: &str, offset: usize, out: &mut Vec<ParsedBlock>) {
    let mut depth = 0usize;
    let mut current: Option<ParsedBlock> = None;
    for (event, place) in Parser::new_ext(text, markdown_options()).into_offset_iter() {
        let verbatim = text.get(place.clone());
        let range = SourceRange::new(place.start + offset, place.end + offset);
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    current = Some(ParsedBlock::new(container_kind(&tag), range));
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    out.extend(current.take());
                }
            }
            Event::Text(fragment) if depth > 0 && verbatim == Some(fragment.as_ref()) => {
                append_heading_text(current.as_mut(), &source[range.to_range()]);
            }
            Event::Text(fragment) | Event::Code(fragment) if depth > 0 => {
                append_heading_text(current.as_mut(), &fragment);
            }
            Event::SoftBreak | Event::HardBreak if depth > 0 => {
                append_heading_text(current.as_mut(), " ");
            }
            _ if depth == 0 => out.push(ParsedBlock::new(leaf_kind(&event), range)),
            _ => {}
        }
    }
}

fn append_heading_text(block: Option<&mut ParsedBlock>, fragment: &str) {
    if let Some(text) = block.and_then(|block| block.heading_text.as_mut()) {
        text.push_str(fragment);
    }
}

fn container_kind(tag: &Tag<'_>) -> BlockKind {
    match tag {
        Tag::Paragraph => BlockKind::Paragraph,
        Tag::Heading { level, .. } => BlockKind::Heading {
            level: *level as u8,
        },
        Tag::BlockQuote(_) => BlockKind::BlockQuote,
        Tag::CodeBlock(kind) => BlockKind::CodeBlock {
            fenced: matches!(kind, CodeBlockKind::Fenced(_)),
        },
        Tag::HtmlBlock => BlockKind::Html,
        Tag::List(start) => BlockKind::List {
            ordered: start.is_some(),
        },
        Tag::FootnoteDefinition(_) => BlockKind::FootnoteDefinition,
        Tag::Table(_) => BlockKind::Table,
        Tag::MetadataBlock(_) => BlockKind::Frontmatter,
        _ => BlockKind::Other,
    }
}

fn leaf_kind(event: &Event<'_>) -> BlockKind {
    match event {
        Event::Rule => BlockKind::ThematicBreak,
        Event::Html(_) | Event::InlineHtml(_) => BlockKind::Html,
        _ => BlockKind::Other,
    }
}

fn finalize(source: &str, body_start: usize, raw: Vec<ParsedBlock>) -> Vec<ParsedBlock> {
    let bytes = source.as_bytes();
    let mut blocks = Vec::with_capacity(raw.len());
    let mut cursor = body_start;
    for block in raw {
        let range = trim_blank_lines(bytes, block.range);
        let blank = bytes[range.to_range()].iter().all(|b| is_blank_byte(*b));
        if blank || range.start < cursor {
            continue;
        }
        let range = include_leading_indent(bytes, body_start, cursor, range);
        let gap = SourceRange::new(cursor, range.start);
        push_gap_blocks(source, body_start, gap, &mut blocks);
        cursor = range.end;
        blocks.push(ParsedBlock { range, ..block });
    }
    let tail = SourceRange::new(cursor, source.len());
    push_gap_blocks(source, body_start, tail, &mut blocks);
    blocks
}

fn include_leading_indent(
    bytes: &[u8],
    body_start: usize,
    floor: usize,
    range: SourceRange,
) -> SourceRange {
    let line_start = bytes[..range.start]
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(body_start, |newline| newline + 1);
    let indent_only = bytes[line_start..range.start]
        .iter()
        .all(|b| matches!(b, b' ' | b'\t'));
    if line_start >= floor && indent_only {
        SourceRange::new(line_start, range.end)
    } else {
        range
    }
}

fn is_blank_byte(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn is_blank_char(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn trim_blank_lines(bytes: &[u8], range: SourceRange) -> SourceRange {
    let mut start = range.start;
    while let Some(newline) = bytes[start..range.end].iter().position(|b| *b == b'\n') {
        if bytes[start..start + newline]
            .iter()
            .all(|b| is_blank_byte(*b))
        {
            start += newline + 1;
        } else {
            break;
        }
    }
    let mut end = range.end;
    loop {
        let before = end;
        while end > start && matches!(bytes[end - 1], b'\r' | b'\n') {
            end -= 1;
        }
        if let Some(newline) = bytes[start..end].iter().rposition(|b| *b == b'\n') {
            let line_start = start + newline + 1;
            if bytes[line_start..end].iter().all(|b| is_blank_byte(*b)) {
                end = line_start;
            }
        }
        if end == before {
            return SourceRange::new(start, end);
        }
    }
}

fn push_gap_blocks(source: &str, body_start: usize, gap: SourceRange, out: &mut Vec<ParsedBlock>) {
    let to_block = |range| gap_block(source, body_start, gap.start, range);
    let mut chunk: Option<SourceRange> = None;
    let mut line_start = gap.start;
    for line in source[gap.to_range()].split_inclusive('\n') {
        let line_range = SourceRange::new(line_start, line_start + line.len());
        line_start = line_range.end;
        if line.bytes().all(is_blank_byte) {
            out.extend(chunk.take().map(to_block));
        } else {
            let start = chunk.map_or(line_range.start, |range| range.start);
            chunk = Some(SourceRange::new(start, line_range.end));
        }
    }
    out.extend(chunk.map(to_block));
}

fn gap_block(source: &str, body_start: usize, floor: usize, chunk: SourceRange) -> ParsedBlock {
    let text = &source[chunk.to_range()];
    let leading = text.len() - text.trim_start_matches(is_blank_char).len();
    let trailing = text.len() - text.trim_end_matches(is_blank_char).len();
    let trimmed = SourceRange::new(chunk.start + leading, chunk.end - trailing);
    let range = include_leading_indent(source.as_bytes(), body_start, floor, trimmed);
    let kind = if source[trimmed.to_range()].starts_with('[') {
        BlockKind::LinkDefinitions
    } else {
        BlockKind::Other
    };
    ParsedBlock::new(kind, range)
}
