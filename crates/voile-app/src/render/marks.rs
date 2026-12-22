use std::ops::Range;

use voile_core::document::{Document, SourceRange};
use voile_core::search::find_terms;

use super::model::{Code, CodeRun, Highlight, Mark, Node, Run};
use super::page::{Page, RenderedBlock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MarkTarget {
    pub block: usize,
    pub nth: usize,
}

impl MarkTarget {
    pub(crate) fn locate(document: &Document, terms: &[String], at: SourceRange) -> Option<Self> {
        let block = document.block_at(at.start)?;
        let index = document.index_of(block.id())?;
        let range = block.range();
        let nth = find_terms(&document.source()[range.to_range()], terms)
            .iter()
            .filter(|found| range.start + found.start < at.start)
            .count();
        Some(Self { block: index, nth })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Marks {
    pub terms: Vec<String>,
    pub current: Option<MarkTarget>,
}

impl Marks {
    pub(crate) fn mark_block(&self, index: usize, nodes: &[Node]) -> (usize, Option<Vec<Node>>) {
        let current = self
            .current
            .filter(|target| target.block == index)
            .map(|target| target.nth);
        let mut walker = Marker {
            terms: &self.terms,
            current,
            seen: 0,
        };
        let marked = walker.nodes(nodes);
        (walker.seen, (walker.seen > 0).then_some(marked))
    }
}

impl RenderedBlock {
    pub(super) fn apply_marks(&mut self, marks: Option<&Marks>, index: usize) {
        (self.hits, self.marked) = marks.map_or((0, None), |marks| {
            marks.mark_block(index, &self.parsed.nodes)
        });
    }
}

impl Page {
    pub(crate) fn mark_targets(&self) -> Vec<MarkTarget> {
        self.blocks
            .iter()
            .enumerate()
            .flat_map(|(block, rendered)| {
                (0..rendered.hits).map(move |nth| MarkTarget { block, nth })
            })
            .collect()
    }

    pub(crate) fn marked_terms(&self) -> Option<&[String]> {
        self.marks.as_ref().map(|marks| marks.terms.as_slice())
    }

    pub(crate) fn set_current_mark(&mut self, current: Option<MarkTarget>) {
        let Some(marks) = self.marks.as_mut() else {
            return;
        };
        let previous = std::mem::replace(&mut marks.current, current);
        for index in [previous, current]
            .into_iter()
            .flatten()
            .map(|target| target.block)
        {
            if let Some(block) = self.blocks.get_mut(index) {
                block.apply_marks(self.marks.as_ref(), index);
            }
        }
    }
}

struct Marker<'a> {
    terms: &'a [String],
    current: Option<usize>,
    seen: usize,
}

impl Marker<'_> {
    fn nodes(&mut self, nodes: &[Node]) -> Vec<Node> {
        nodes.iter().map(|node| self.node(node)).collect()
    }

    fn node(&mut self, node: &Node) -> Node {
        match node {
            Node::Heading { level, text } => Node::Heading {
                level: *level,
                text: self.runs(text),
            },
            Node::Paragraph(runs) => Node::Paragraph(self.runs(runs)),
            Node::Code(code) => Node::Code(self.code(code)),
            Node::Raw(code) => Node::Raw(self.code(code)),
            Node::List { start, items } => Node::List {
                start: *start,
                items: items
                    .iter()
                    .map(|item| super::model::ListItem {
                        task: item.task,
                        marker: item.marker,
                        body: self.nodes(&item.body),
                    })
                    .collect(),
            },
            Node::Quote(body) => Node::Quote(self.nodes(body)),
            Node::Footnote { number, body } => Node::Footnote {
                number: *number,
                body: self.nodes(body),
            },
            Node::Rule => Node::Rule,
            Node::Table(table) => {
                let mut table = table.clone();
                for cell in table
                    .header
                    .iter_mut()
                    .chain(table.rows.iter_mut().flatten())
                {
                    *cell = self.runs(cell);
                }
                Node::Table(table)
            }
        }
    }

    fn found(&mut self, text: &str, skip: &[Range<usize>]) -> Vec<(Range<usize>, Highlight)> {
        find_terms(text, self.terms)
            .into_iter()
            .filter(|range| {
                !skip
                    .iter()
                    .any(|image| range.start < image.end && image.start < range.end)
            })
            .map(|range| {
                let highlight = if self.current == Some(self.seen) {
                    Highlight::Current
                } else {
                    Highlight::Match
                };
                self.seen += 1;
                (range.to_range(), highlight)
            })
            .collect()
    }

    fn runs(&mut self, runs: &[Run]) -> Vec<Run> {
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        let found = self.found(&text, &image_ranges(runs));
        if found.is_empty() {
            return runs.to_vec();
        }
        let mut marked = Vec::with_capacity(runs.len() + found.len() * 2);
        let mut offset = 0;
        for run in runs {
            let span = offset..offset + run.text.len();
            offset = span.end;
            let pieces = split(span.clone(), &found);
            let count = pieces.len();
            for (index, (range, highlight)) in pieces.into_iter().enumerate() {
                let local = range.start - span.start..range.end - span.start;
                marked.push(Run {
                    text: run.text[local].to_owned(),
                    mark: edge_mark(run.mark, index == 0, index + 1 == count),
                    highlight,
                    ..run.clone()
                });
            }
        }
        marked
    }

    fn code(&mut self, code: &Code) -> Code {
        let found = self.found(&code.text, &[]);
        if found.is_empty() {
            return code.clone();
        }
        let runs = code
            .runs
            .iter()
            .flat_map(|run| {
                split(run.range.clone(), &found)
                    .into_iter()
                    .map(|(range, highlight)| CodeRun {
                        range,
                        highlight,
                        ..run.clone()
                    })
            })
            .collect();
        Code {
            runs,
            ..code.clone()
        }
    }
}

fn split(
    span: Range<usize>,
    found: &[(Range<usize>, Highlight)],
) -> Vec<(Range<usize>, Highlight)> {
    let mut pieces = Vec::new();
    let mut at = span.start;
    for (range, highlight) in found {
        let start = range.start.max(span.start);
        let end = range.end.min(span.end);
        if start >= end {
            continue;
        }
        if start > at {
            pieces.push((at..start, Highlight::None));
        }
        pieces.push((start..end, *highlight));
        at = end;
    }
    if at < span.end || pieces.is_empty() {
        pieces.push((at..span.end, Highlight::None));
    }
    pieces
}

fn image_ranges(runs: &[Run]) -> Vec<Range<usize>> {
    let mut offset = 0;
    let mut ranges = Vec::new();
    for run in runs {
        let end = offset + run.text.len();
        if matches!(run.mark, Mark::Image(_)) {
            ranges.push(offset..end);
        }
        offset = end;
    }
    ranges
}

fn edge_mark(mark: Mark, first_piece: bool, last_piece: bool) -> Mark {
    match mark {
        Mark::Code { first, last } => Mark::Code {
            first: first && first_piece,
            last: last && last_piece,
        },
        other => other,
    }
}
