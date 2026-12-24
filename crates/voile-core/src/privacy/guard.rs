use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

use super::redact::concealed;
use super::{CLOSE, OPEN, REDACTED, mark_private};
use crate::document::{Block, Document, SourceRange, content_start, markdown_options};

const CODE_INDENT: usize = 4;
const DELIMITERS: [char; 7] = ['|', '-', ':', '>', ' ', '\t', '\r'];
const INTERACTING: [char; 7] = ['`', '<', '>', '[', ']', '|', ')'];

pub(super) fn is_safe(before: &str, after: &str) -> bool {
    let has_private = |text: &str| !placeholders(text).is_empty() || !concealed(text).is_empty();
    if !has_private(before) && !has_private(after) {
        return true;
    }
    match (Shape::of(before), Shape::of(after)) {
        (Some(before), Some(after)) => before.allows(&after),
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Cell,
    CodeLine,
    FenceOpening,
}

struct Leaf {
    kind: Kind,
    range: Range<usize>,
}

struct Holder<'a> {
    kind: Kind,
    parts: Vec<&'a str>,
    block: &'a str,
    may_split: bool,
}

struct Shape<'a> {
    holders: Vec<Holder<'a>>,
    definitions: Definitions,
    blocks: Vec<Definitions>,
}

#[derive(PartialEq, Eq)]
struct Definitions {
    links: Vec<String>,
    footnotes: Vec<String>,
}

impl<'a> Shape<'a> {
    fn of(text: &'a str) -> Option<Self> {
        let private = placeholders(text);
        if concealed(text) != private || has_lone_return(text) {
            return None;
        }
        let (leaves, definitions) = parse(text);
        let document = Document::new(text);
        let mut holders = Vec::new();
        let mut blocks = Vec::new();
        let mut parsed = None;
        let mut rest = private.as_slice();
        while let Some(first) = rest.first() {
            let outer = first.start - OPEN.len()..first.end + CLOSE.len();
            let leaf = leaves
                .iter()
                .find(|leaf| leaf.range.start <= outer.start && outer.end <= leaf.range.end)?;
            if leaf.kind == Kind::FenceOpening {
                return None;
            }
            let count = rest.partition_point(|range| range.end <= leaf.range.end);
            let (inside, after) = rest.split_at(count);
            let block = document
                .block_at(outer.start)
                .map_or(SourceRange::new(0, text.len()), Block::range);
            if leaf.kind != Kind::CodeLine && parsed != Some(block) {
                blocks.push(parse(&text[block.to_range()]).1);
                parsed = Some(block);
            }
            let block = surroundings(text, block);
            holders.push(Holder::new(text, leaf, inside, block));
            rest = after;
        }
        Some(Self {
            holders,
            definitions,
            blocks,
        })
    }

    fn allows(&self, after: &Shape<'_>) -> bool {
        self.holders.len() == after.holders.len()
            && self.blocks == after.blocks
            && self
                .holders
                .iter()
                .zip(&after.holders)
                .all(|(before, after)| before.allows(after))
            && (self.definitions.links == after.definitions.links
                || self.holders.iter().all(Holder::ignores_links))
            && (self.definitions.footnotes == after.definitions.footnotes
                || self.holders.iter().all(Holder::ignores_footnotes))
    }
}

impl<'a> Holder<'a> {
    fn new(text: &'a str, leaf: &Leaf, private: &[SourceRange], block: &'a str) -> Self {
        let mut parts = Vec::with_capacity(private.len() + 1);
        let mut at = leaf.range.start;
        for range in private {
            parts.push(&text[at..range.start - OPEN.len()]);
            at = range.end + CLOSE.len();
        }
        parts.push(&text[at..leaf.range.end]);
        let has_loose_marker = block.matches(OPEN).count() != placeholders(block).len();
        let splits = || {
            private.iter().any(|range| {
                let indent = Indent::before(text, range.start - OPEN.len());
                indent == Indent::Deep
                    || is_above_delimiters(text, range.end)
                    || (indent == Indent::Shallow
                        && (leaf.kind == Kind::Cell
                            || private.len() > 1
                            || !parts.iter().all(|part| is_inert(part))))
            })
        };
        let may_split = leaf.kind != Kind::CodeLine && (has_loose_marker || splits());
        Self {
            may_split,
            kind: leaf.kind,
            parts,
            block,
        }
    }

    fn allows(&self, after: &Holder<'_>) -> bool {
        let last = self.parts.len() - 1;
        if self.kind != after.kind || self.parts.len() != after.parts.len() {
            return false;
        }
        if self.may_split || after.may_split {
            return self.block == after.block && self.parts == after.parts;
        }
        self.parts
            .iter()
            .zip(&after.parts)
            .enumerate()
            .all(|(index, (before, after))| {
                let outside = index == 0 || index == last;
                before == after || (outside && is_inert(before) && is_inert(after))
            })
    }

    fn ignores_links(&self) -> bool {
        self.kind == Kind::CodeLine
    }

    fn ignores_footnotes(&self) -> bool {
        self.kind == Kind::CodeLine
            || (self.parts.len() == 2 && !self.parts.iter().any(|part| part.contains(['[', ']'])))
    }
}

fn surroundings(text: &str, range: SourceRange) -> &str {
    let is_blank = |line: &&str| line.trim().is_empty();
    let line_start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let above: usize = text[..line_start]
        .split_inclusive('\n')
        .rev()
        .take_while(|line| !is_blank(line))
        .map(str::len)
        .sum();
    let below: usize = text[range.end..]
        .split_inclusive('\n')
        .enumerate()
        .take_while(|(index, line)| *index == 0 || !is_blank(line))
        .map(|(_, line)| line.len())
        .sum();
    &text[line_start - above..range.end + below]
}

fn is_above_delimiters(text: &str, at: usize) -> bool {
    let below = text[at..].split('\n').nth(1).unwrap_or_default();
    below.contains('-') && below.trim_matches(DELIMITERS).is_empty()
}

fn has_lone_return(text: &str) -> bool {
    text.split('\r').skip(1).any(|rest| !rest.starts_with('\n'))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Indent {
    Shallow,
    Deep,
    AfterText,
}

impl Indent {
    fn before(text: &str, at: usize) -> Self {
        let line = text[..at].rsplit('\n').next().unwrap_or_default();
        let blank = &line[line.trim_end_matches([' ', '\t']).len()..];
        if !line.trim_matches([' ', '\t', '>']).is_empty() {
            Self::AfterText
        } else if blank.len() >= CODE_INDENT || blank.contains('\t') {
            Self::Deep
        } else {
            Self::Shallow
        }
    }
}

fn is_inert(text: &str) -> bool {
    !text.contains(INTERACTING)
}

pub(super) fn placeholders(text: &str) -> Vec<SourceRange> {
    let token = [OPEN, REDACTED, CLOSE].concat();
    text.match_indices(&token)
        .map(|(at, _)| {
            let start = at + OPEN.len();
            SourceRange::new(start, start + REDACTED.len())
        })
        .collect()
}

fn parse(text: &str) -> (Vec<Leaf>, Definitions) {
    let offset = content_start(text);
    let marked = mark_private(text);
    let parser = Parser::new_ext(&marked[offset..], markdown_options());
    let links = parser
        .reference_definitions()
        .iter()
        .map(|(label, definition)| format!("[{label}]: {} {:?}", definition.dest, definition.title))
        .collect();
    let mut definitions = Definitions {
        links,
        footnotes: Vec::new(),
    };
    let mut leaves = Leaves::default();
    for (event, range) in parser.into_offset_iter() {
        let range = range.start + offset..range.end + offset;
        if let Event::Start(Tag::FootnoteDefinition(label)) = &event {
            definitions.footnotes.push(label.to_string());
        }
        leaves.add(text, &event, range);
    }
    leaves.close();
    definitions.links.sort_unstable();
    definitions.footnotes.sort_unstable();
    (leaves.found, definitions)
}

#[derive(Default)]
struct Leaves {
    found: Vec<Leaf>,
    open: Option<Range<usize>>,
    in_cell: bool,
    in_code: bool,
}

impl Leaves {
    fn add(&mut self, text: &str, event: &Event<'_>, range: Range<usize>) {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                self.close();
                self.in_code = true;
                self.code_lines(text, range, matches!(kind, CodeBlockKind::Fenced(_)));
            }
            Event::End(TagEnd::CodeBlock) => self.in_code = false,
            Event::Start(tag) if is_block(tag) => {
                self.close();
                self.in_cell = matches!(tag, Tag::TableCell);
            }
            Event::End(tag) if is_block_end(*tag) => {
                self.close();
                self.in_cell = false;
            }
            Event::Rule | Event::Html(_) | Event::TaskListMarker(_) => {}
            _ if self.in_code => {}
            _ => {
                let open = self.open.get_or_insert_with(|| range.clone());
                let start = text[..range.start].trim_end_matches('\\').len();
                open.start = open.start.min(start);
                open.end = open.end.max(range.end);
            }
        }
    }

    fn close(&mut self) {
        let kind = if self.in_cell { Kind::Cell } else { Kind::Text };
        self.found
            .extend(self.open.take().map(|range| Leaf { kind, range }));
    }

    fn code_lines(&mut self, text: &str, range: Range<usize>, fenced: bool) {
        let first = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
        let mut start = first;
        for line in text[first..].split_inclusive('\n') {
            if start >= range.end {
                break;
            }
            self.found.push(Leaf {
                kind: if fenced && start == first {
                    Kind::FenceOpening
                } else {
                    Kind::CodeLine
                },
                range: start..start + line.len(),
            });
            start += line.len();
        }
    }
}

fn is_block(tag: &Tag<'_>) -> bool {
    !matches!(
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

fn is_block_end(tag: TagEnd) -> bool {
    !matches!(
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
