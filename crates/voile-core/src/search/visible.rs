use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag};

use super::find::find_terms;
use crate::document::{SourceRange, content_start, markdown_options};
use crate::privacy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Shown,
    Syntax,
    Markup(usize),
}

pub(super) struct Glyph {
    pub(super) offset: usize,
    pub(super) text: char,
    pub(super) private: bool,
}

pub(super) struct Visible {
    pub(super) glyphs: Vec<Glyph>,
    pub(super) hits: Vec<SourceRange>,
}

pub(super) struct Wanted<'a> {
    pub(super) from: usize,
    pub(super) at: usize,
    pub(super) length: usize,
    pub(super) first: Option<SourceRange>,
    pub(super) terms: &'a [String],
}

struct Parts {
    from: usize,
    bytes: Vec<Part>,
    elements: usize,
    entities: Vec<(Range<usize>, String)>,
}

pub(super) fn visible(body: &str, wanted: &Wanted<'_>) -> Visible {
    let marked = privacy::mark_private(body);
    let private: Vec<Range<usize>> = privacy::private_spans(body)
        .into_iter()
        .map(|span| span.content().to_range())
        .collect();
    let mut parts = Parts::read(&marked, wanted);
    parts.hide_private_markers(&private);
    let end = parts.end();
    let hits: Vec<SourceRange> = find_terms(&body[parts.from..end], wanted.terms)
        .into_iter()
        .map(|hit| SourceRange::new(hit.start + parts.from, hit.end + parts.from))
        .collect();
    for hit in &hits {
        let text = &body[hit.to_range()];
        let is_first = wanted.first.is_some_and(|first| first.start == hit.start);
        if is_first || !text.chars().any(char::is_alphanumeric) {
            parts.reveal(body, hit.to_range());
        }
    }
    let hits = hits
        .into_iter()
        .filter(|hit| parts.shows(body, hit.to_range()))
        .collect();
    Visible {
        glyphs: glyphs(body, &parts, &private),
        hits,
    }
}

impl Parts {
    fn read(marked: &str, wanted: &Wanted<'_>) -> Self {
        let mut found = Self {
            from: wanted.from,
            bytes: Vec::new(),
            elements: 0,
            entities: Vec::new(),
        };
        found.cover(wanted.first.map_or(wanted.at, |first| first.end));
        let start = content_start(marked);
        let mut remaining = wanted.length;
        let parser = Parser::new_ext(&marked[start..], markdown_options());
        for (event, range) in parser.into_offset_iter() {
            let range = range.start + start..range.end + start;
            if range.end <= wanted.from {
                continue;
            }
            let shown = found.place(marked, &event, range);
            if shown.end > wanted.at {
                let counted = marked[shown].chars().filter(|ch| !ch.is_whitespace());
                remaining = remaining.saturating_sub(counted.take(remaining).count());
                if remaining == 0 {
                    return found;
                }
            }
        }
        found.cover(marked.len());
        found
    }

    fn place(&mut self, marked: &str, event: &Event<'_>, range: Range<usize>) -> Range<usize> {
        let nothing = range.start..range.start;
        match event {
            Event::Start(
                Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Link { .. }
                | Tag::Image { .. },
            )
            | Event::FootnoteReference(_) => {
                self.element(range);
                nothing
            }
            Event::Code(_) => {
                let content = code_content(marked, range.clone());
                self.element(range);
                self.fill(content.clone(), Part::Shown);
                content
            }
            Event::Text(text) => {
                let source = &marked[range.clone()];
                if source.starts_with('&') && source != text.as_ref() {
                    self.entities.push((range.clone(), text.to_string()));
                }
                self.fill(range.clone(), Part::Shown);
                range
            }
            Event::InlineHtml(html) if is_line_break(html) => nothing,
            Event::Html(_) | Event::InlineHtml(_) => {
                self.fill(range.clone(), Part::Shown);
                range
            }
            _ => nothing,
        }
    }

    fn element(&mut self, range: Range<usize>) {
        self.elements += 1;
        self.fill(range, Part::Markup(self.elements));
    }

    fn cover(&mut self, end: usize) {
        let length = end.saturating_sub(self.from).max(self.bytes.len());
        self.bytes.resize(length, Part::Syntax);
    }

    fn fill(&mut self, range: Range<usize>, part: Part) {
        let start = range.start.saturating_sub(self.from);
        let end = range.end.saturating_sub(self.from);
        self.cover(range.end);
        if start < end {
            self.bytes[start..end].fill(part);
        }
    }

    fn end(&self) -> usize {
        self.from + self.bytes.len()
    }

    fn at(&self, offset: usize) -> Part {
        offset
            .checked_sub(self.from)
            .and_then(|index| self.bytes.get(index))
            .copied()
            .unwrap_or(Part::Syntax)
    }

    fn hide_private_markers(&mut self, private: &[Range<usize>]) {
        let end = self.end();
        for content in private {
            self.elements += 1;
            let open = content.start - privacy::OPEN.len()..content.start;
            let close = content.end..content.end + privacy::CLOSE.len();
            for marker in [open, close] {
                if marker.end <= end {
                    self.fill(marker, Part::Markup(self.elements));
                }
            }
        }
    }

    fn reveal(&mut self, body: &str, hit: Range<usize>) {
        self.entities
            .retain(|(range, _)| range.end <= hit.start || range.start >= hit.end);
        for offset in hit {
            match self.at(offset) {
                Part::Shown => {}
                Part::Markup(element) => {
                    for part in &mut self.bytes {
                        if *part == Part::Markup(element) {
                            *part = Part::Shown;
                        }
                    }
                }
                Part::Syntax => self.reveal_syntax(body, offset),
            }
        }
    }

    fn reveal_syntax(&mut self, body: &str, offset: usize) {
        let bytes = body.as_bytes();
        let hidden = |at: &usize| self.at(*at) == Part::Syntax && bytes[*at] != b'\n';
        let start = (self.from..offset).rev().take_while(hidden).last();
        let end = (offset..self.end()).take_while(hidden).last();
        if let Some(end) = end {
            self.fill(start.unwrap_or(offset)..end + 1, Part::Shown);
        }
    }

    fn shows(&self, body: &str, hit: Range<usize>) -> bool {
        let replaced = self
            .entities
            .iter()
            .any(|(range, _)| range.start < hit.end && hit.start < range.end);
        !replaced
            && body[hit.clone()]
                .char_indices()
                .all(|(index, ch)| ch.is_whitespace() || self.at(hit.start + index) == Part::Shown)
    }
}

fn glyphs(body: &str, parts: &Parts, private: &[Range<usize>]) -> Vec<Glyph> {
    let mut glyphs: Vec<Glyph> = Vec::new();
    let mut space: Option<usize> = None;
    let mut entities = parts.entities.iter().peekable();
    let mut skip_to = parts.from;
    let mut push = |offset: usize, ch: char, space: &mut Option<usize>| {
        if ch.is_whitespace() {
            space.get_or_insert(offset);
            return;
        }
        let is_private = |at: usize| {
            let index = private.partition_point(|range| range.end <= at);
            private.get(index).is_some_and(|range| range.contains(&at))
        };
        if let Some(at) = space.take().filter(|_| !glyphs.is_empty()) {
            glyphs.push(Glyph {
                offset: at,
                text: ' ',
                private: is_private(at),
            });
        }
        glyphs.push(Glyph {
            offset,
            text: ch,
            private: is_private(offset),
        });
    };
    for (index, ch) in body[parts.from..parts.end()].char_indices() {
        let offset = parts.from + index;
        if offset < skip_to {
            continue;
        }
        if let Some((range, text)) = entities.next_if(|(range, _)| range.start <= offset) {
            for ch in text.chars() {
                push(offset, ch, &mut space);
            }
            skip_to = range.end;
            continue;
        }
        let separates = match parts.at(offset) {
            Part::Shown => {
                push(offset, ch, &mut space);
                false
            }
            Part::Syntax => ch != '\\',
            Part::Markup(_) => ch == '\n',
        };
        if separates {
            space.get_or_insert(offset);
        }
    }
    glyphs
}

fn code_content(text: &str, range: Range<usize>) -> Range<usize> {
    let source = &text[range.clone()];
    let ticks = source.len() - source.trim_start_matches('`').len();
    if ticks * 2 >= source.len() {
        return range;
    }
    range.start + ticks..range.end - ticks
}

fn is_line_break(html: &str) -> bool {
    let name = html.trim_matches(['<', '>', '/', ' ']);
    name.eq_ignore_ascii_case("br")
}
