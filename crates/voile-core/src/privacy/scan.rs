use std::collections::BTreeSet;
use std::ops::Range;

use super::places::{Places, leaf_of};
use super::{
    CLOSE, CLOSE_SENTINEL, OPEN, OPEN_SENTINEL, PLAIN_CLOSE_SENTINEL, PLAIN_OPEN_SENTINEL,
    PrivateSpan, SENTINELS,
};

const MAX_ROUNDS: usize = 16;
const NEUTRAL: char = '\u{90}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pair {
    pub(super) span: PrivateSpan,
    pub(super) in_heading: bool,
}

pub(super) fn pairs(text: &str) -> Vec<Pair> {
    let mut pairs: Vec<Pair> = matched(text)
        .into_iter()
        .map(|span| Pair {
            span,
            in_heading: false,
        })
        .collect();
    if pairs.is_empty() {
        return pairs;
    }
    let places = Places::parse(&substitute(text, &pairs));
    for pair in &mut pairs {
        pair.in_heading = places.is_in_heading(&pair.span.outer().to_range());
    }
    pairs
}

fn matched(text: &str) -> Vec<PrivateSpan> {
    if !has_markers(text) {
        return Vec::new();
    }
    let mut ignored = BTreeSet::new();
    let mut spans = Vec::new();
    for _ in 0..MAX_ROUNDS {
        spans = candidates(text, &ignored);
        if spans.is_empty() {
            return spans;
        }
        let places = Places::parse(&substitute_spans(text, &spans));
        let before = ignored.len();
        spans.retain(|span| accept(text, *span, &places, &mut ignored));
        if ignored.len() == before {
            return spans;
        }
        for raw in &places.raw {
            ignored.extend(markers_in(text, raw.clone()));
        }
    }
    spans
}

pub(super) fn has_markers(text: &str) -> bool {
    text.contains(OPEN) && text.contains(CLOSE)
}

fn substitute_spans(text: &str, spans: &[PrivateSpan]) -> String {
    replace_markers(text, spans, |_| (OPEN_SENTINEL, CLOSE_SENTINEL))
}

pub(super) fn substitute(text: &str, pairs: &[Pair]) -> String {
    let spans: Vec<PrivateSpan> = pairs.iter().map(|pair| pair.span).collect();
    replace_markers(text, &spans, |index| {
        if pairs[index].in_heading {
            (PLAIN_OPEN_SENTINEL, PLAIN_CLOSE_SENTINEL)
        } else {
            (OPEN_SENTINEL, CLOSE_SENTINEL)
        }
    })
}

fn replace_markers(
    text: &str,
    spans: &[PrivateSpan],
    sentinels: impl Fn(usize) -> (char, char),
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (index, span) in spans.iter().enumerate() {
        let (open, close) = sentinels(index);
        push_neutral(&mut out, &text[at..span.open]);
        out.push(open);
        push_neutral(&mut out, &text[span.open + OPEN.len()..span.close]);
        out.push(close);
        at = span.close + CLOSE.len();
    }
    push_neutral(&mut out, &text[at..]);
    out
}

fn push_neutral(out: &mut String, text: &str) {
    if text.contains(SENTINELS) {
        out.push_str(&text.replace(SENTINELS, NEUTRAL.encode_utf8(&mut [0; 4])));
    } else {
        out.push_str(text);
    }
}

fn accept(text: &str, span: PrivateSpan, places: &Places, ignored: &mut BTreeSet<usize>) -> bool {
    let open = leaf_of(&places.text, span.open..span.open + OPEN.len());
    let close = leaf_of(&places.text, span.close..span.close + CLOSE.len());
    if open.is_none() {
        ignored.insert(span.open);
    }
    let Some(close_leaf) = close else {
        ignored.insert(span.close);
        return false;
    };
    if open.is_some_and(|leaf| leaf != close_leaf) {
        ignored.insert(span.open);
        ignored.extend(
            text[span.open..span.close]
                .match_indices(OPEN)
                .map(|(at, _)| span.open + at)
                .filter(|at| {
                    leaf_of(&places.text, *at..at + OPEN.len())
                        .is_some_and(|leaf| leaf != close_leaf)
                }),
        );
    }
    open == close
}

fn markers_in(text: &str, range: Range<usize>) -> impl Iterator<Item = usize> + '_ {
    let start = range.start;
    let raw = text.get(range).unwrap_or_default();
    raw.match_indices(OPEN)
        .chain(raw.match_indices(CLOSE))
        .map(move |(at, _)| start + at)
}

fn candidates(text: &str, ignored: &BTreeSet<usize>) -> Vec<PrivateSpan> {
    let mut spans = Vec::new();
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        line_candidates(line, line_start, ignored, &mut spans);
        line_start += line.len();
    }
    spans
}

fn line_candidates(
    line: &str,
    offset: usize,
    ignored: &BTreeSet<usize>,
    out: &mut Vec<PrivateSpan>,
) {
    let find = |marker: &str, from: usize| {
        line.get(from..)?
            .match_indices(marker)
            .map(|(at, _)| from + at)
            .find(|at| !is_escaped(line, *at) && !ignored.contains(&(offset + at)))
    };
    let mut from = 0;
    while let Some(open) = find(OPEN, from) {
        let content_start = open + OPEN.len();
        let Some(close) = find(CLOSE, content_start) else {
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

pub(super) fn is_escaped(line: &str, position: usize) -> bool {
    let backslashes = line.as_bytes()[..position]
        .iter()
        .rev()
        .take_while(|byte| **byte == b'\\')
        .count();
    backslashes % 2 == 1
}
