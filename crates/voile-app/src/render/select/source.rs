use std::ops::Range;

use voile_core::privacy;

use super::{PieceKey, Selection};
use crate::render::model::{Mark, Node, Run, Table};
use crate::render::page::Page;

impl Page {
    pub(crate) fn selection_sources(&self) -> Vec<(usize, Range<usize>)> {
        let Some((start, end)) = self.selection.map(Selection::ordered) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for block in start.key.block..=end.key.block {
            let Some(rendered) = self.blocks.get(block) else {
                break;
            };
            let marked = privacy::mark_private(&rendered.source);
            let marked = privacy::restore_plain(&marked);
            for (piece, runs) in run_pieces(&rendered.parsed.nodes).into_iter().enumerate() {
                let key = PieceKey { block, piece };
                let Some(runs) = runs.filter(|_| start.key <= key && key <= end.key) else {
                    continue;
                };
                let from = if key == start.key { start.offset } else { 0 };
                let to = if key == end.key {
                    end.offset
                } else {
                    usize::MAX
                };
                if let Some(range) = source_range(runs, &marked, from..to) {
                    found.push((block, range));
                }
            }
        }
        found
    }
}

fn run_pieces(nodes: &[Node]) -> Vec<Option<&[Run]>> {
    let mut pieces = Vec::new();
    collect(nodes, &mut pieces);
    pieces
}

fn collect<'a>(nodes: &'a [Node], out: &mut Vec<Option<&'a [Run]>>) {
    for node in nodes {
        match node {
            Node::Heading { text, .. } | Node::Paragraph(text) => out.push(Some(text)),
            Node::Code(_) | Node::Raw(_) => out.push(None),
            Node::Rule => {}
            Node::List { items, .. } => {
                for item in items {
                    collect(&item.body, out);
                }
            }
            Node::Quote(body) | Node::Footnote { body, .. } => collect(body, out),
            Node::Table(table) => cells(table, out),
        }
    }
}

fn cells<'a>(table: &'a Table, out: &mut Vec<Option<&'a [Run]>>) {
    let columns = table.header.len();
    for cells in std::iter::once(&table.header).chain(&table.rows) {
        for column in 0..columns {
            out.push(Some(cells.get(column).map_or(&[][..], Vec::as_slice)));
        }
    }
}

fn source_range(runs: &[Run], text: &str, selected: Range<usize>) -> Option<Range<usize>> {
    let mut first = usize::MAX;
    let mut last = 0;
    let mut offset = 0;
    for run in runs {
        let span = offset..offset + run.text.len();
        offset = span.end;
        if span.end <= selected.start || span.start >= selected.end {
            continue;
        }
        let places = align(run, text);
        for ((at, _), place) in run.text.char_indices().zip(places) {
            let at = span.start + at;
            if let Some(place) = place.filter(|_| selected.contains(&at)) {
                first = first.min(place.start);
                last = last.max(place.end);
            }
        }
    }
    (first < last).then_some(first..last)
}

fn align(run: &Run, text: &str) -> Vec<Option<Range<usize>>> {
    let base = run.source.start;
    let Some(source) = text.get(run.source.clone()) else {
        return vec![None; run.text.chars().count()];
    };
    if matches!(run.mark, Mark::Image(_) | Mark::FootnoteReference) {
        return vec![Some(run.source.clone()); run.text.chars().count()];
    }
    if source == run.text {
        return run
            .text
            .char_indices()
            .map(|(at, ch)| Some(base + at..base + at + ch.len_utf8()))
            .collect();
    }
    let mut cursor = 0;
    run.text
        .chars()
        .map(|wanted| {
            let (at, found) = source[cursor..].char_indices().find(|(_, found)| {
                *found == wanted || (wanted.is_whitespace() && found.is_whitespace())
            })?;
            let start = cursor + at;
            cursor = start + found.len_utf8();
            Some(base + start..base + cursor)
        })
        .collect()
}
