use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::document::{content_start, markdown_options};

#[derive(Debug, Default)]
pub(super) struct Places {
    pub(super) text: Vec<(Range<usize>, usize)>,
    pub(super) verbatim: Vec<Range<usize>>,
    pub(super) raw: Vec<Range<usize>>,
    pub(super) headings: Vec<Range<usize>>,
    cells: Vec<Range<usize>>,
}

impl Places {
    pub(super) fn parse(text: &str) -> Self {
        let offset = content_start(text);
        let mut places = Self::default();
        places.raw.push(0..offset);
        let mut leaf = 0usize;
        let mut in_code = false;
        let mut images: Vec<usize> = Vec::new();
        let mut targets: Vec<usize> = Vec::new();
        let parser = Parser::new_ext(&text[offset..], markdown_options());
        for (event, range) in parser.into_offset_iter() {
            let range = range.start + offset..range.end + offset;
            match event {
                Event::Start(Tag::Link { .. }) => targets.push(range.start),
                Event::Start(Tag::Image { .. }) => {
                    targets.push(range.start);
                    images.push(range.start);
                }
                Event::End(tag @ (TagEnd::Link | TagEnd::Image)) => {
                    let label_end = targets.pop().unwrap_or(range.start);
                    if tag == TagEnd::Image
                        && let Some(start) = images.pop()
                    {
                        places.raw.push(start..label_end);
                        places.verbatim.push(start..label_end);
                    }
                    places.raw.push(label_end..range.end);
                    advance(&mut targets, range.end);
                }
                Event::Start(tag) if !is_inline(&tag) => {
                    leaf += 1;
                    if matches!(tag, Tag::Heading { .. }) {
                        places.headings.push(range.clone());
                    }
                    if matches!(tag, Tag::TableCell) {
                        places.cells.push(range.clone());
                    }
                    if matches!(tag, Tag::CodeBlock(_)) {
                        in_code = true;
                        places.raw.push(range.clone());
                        places.verbatim.push(range);
                    }
                }
                Event::End(tag) if !is_inline_end(tag) => {
                    leaf += 1;
                    in_code &= tag != TagEnd::CodeBlock;
                }
                Event::Text(_) if !in_code => {
                    advance(&mut targets, range.end);
                    if images.is_empty() {
                        places.text.push((range, leaf));
                    }
                }
                Event::Code(_) => {
                    advance(&mut targets, range.end);
                    places.raw.push(range.clone());
                    places.verbatim.push(range);
                }
                Event::Html(_) | Event::InlineHtml(_) | Event::FootnoteReference(_) => {
                    advance(&mut targets, range.end);
                    places.raw.push(range);
                }
                _ => {}
            }
        }
        places.text.sort_by_key(|(range, _)| range.start);
        places
    }

    pub(super) fn is_in_heading(&self, wanted: &Range<usize>) -> bool {
        last_before(&self.headings, wanted.start).is_some_and(|heading| wanted.end <= heading.end)
    }

    pub(super) fn is_raw(&self, at: usize) -> bool {
        self.raw.iter().any(|range| range.contains(&at))
    }

    pub(super) fn cell_end(&self, at: usize) -> Option<usize> {
        last_before(&self.cells, at)
            .filter(|cell| at < cell.end)
            .map(|cell| cell.end)
    }
}

fn last_before(ranges: &[Range<usize>], at: usize) -> Option<&Range<usize>> {
    let index = ranges.partition_point(|range| range.start <= at);
    ranges.get(index.checked_sub(1)?)
}

pub(super) fn leaf_of(places: &[(Range<usize>, usize)], wanted: Range<usize>) -> Option<usize> {
    let index = places.partition_point(|(range, _)| range.start <= wanted.start);
    let (range, leaf) = places.get(index.checked_sub(1)?)?;
    (range.start <= wanted.start && wanted.end <= range.end).then_some(*leaf)
}

fn advance(targets: &mut [usize], to: usize) {
    if let Some(end) = targets.last_mut() {
        *end = to.max(*end);
    }
}

fn is_inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Superscript | Tag::Subscript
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
    )
}
