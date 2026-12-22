use std::ops::Range;

use super::display::{Display, Part};
use super::markup::Markup;

pub(crate) fn deletions(
    source: &str,
    markup: &Markup,
    display: &Display,
    range: Range<usize>,
) -> Vec<Range<usize>> {
    let mut removed: Vec<Range<usize>> = Vec::new();
    for chunk in &display.chunks {
        let overlap = chunk.source.start.max(range.start)..chunk.source.end.min(range.end);
        if overlap.is_empty() {
            continue;
        }
        match chunk.part {
            Part::Text | Part::Marker => removed.push(overlap),
            Part::Atomic => removed.push(chunk.source.clone()),
            Part::Hidden | Part::Preedit => {}
        }
    }
    for span in &markup.spans {
        let mut visible = markup
            .runs
            .iter()
            .filter(|run| span.start <= run.source.start && run.source.end <= span.end)
            .peekable();
        if visible.peek().is_none() {
            continue;
        }
        if visible.all(|run| covered(&removed, &run.source)) {
            removed.push(span.clone());
        }
    }
    merge(removed, source.len())
}

fn covered(ranges: &[Range<usize>], target: &Range<usize>) -> bool {
    let mut at = target.start;
    let mut sorted: Vec<&Range<usize>> = ranges.iter().collect();
    sorted.sort_by_key(|range| range.start);
    for range in sorted {
        if range.start <= at && at < range.end {
            at = range.end;
        }
    }
    at >= target.end
}

fn merge(mut ranges: Vec<Range<usize>>, len: usize) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        let range = range.start.min(len)..range.end.min(len);
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Replacement {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    pub cursor: usize,
}

pub(crate) fn replacement(
    source: &str,
    deletions: &[Range<usize>],
    insert_at: usize,
    text: &str,
) -> Replacement {
    let insert_at = deletions
        .iter()
        .find(|range| range.start < insert_at && insert_at < range.end)
        .map_or(insert_at, |range| range.start);
    let low = deletions
        .first()
        .map_or(insert_at, |range| range.start.min(insert_at));
    let high = deletions
        .last()
        .map_or(insert_at, |range| range.end.max(insert_at));
    let mut inserted = String::new();
    let mut cursor = None;
    let mut at = low;
    for range in deletions {
        if cursor.is_none() && insert_at <= range.start {
            inserted.push_str(&source[at..insert_at]);
            inserted.push_str(text);
            cursor = Some(low + inserted.len());
            at = insert_at;
        }
        inserted.push_str(&source[at..range.start]);
        at = range.end;
    }
    if cursor.is_none() {
        inserted.push_str(&source[at..insert_at]);
        inserted.push_str(text);
        cursor = Some(low + inserted.len());
        at = insert_at.max(at);
    }
    inserted.push_str(&source[at..high]);
    Replacement {
        at: low,
        removed: source[low..high].to_owned(),
        inserted,
        cursor: cursor.unwrap_or(low),
    }
}

pub(crate) fn word_right(text: &str, at: usize) -> usize {
    let rest = &text[at..];
    let skipped = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let start = at + skipped;
    let Some(first) = text[start..].chars().next() else {
        return text.len();
    };
    let kind = class(first);
    if kind == Class::Other {
        return start + first.len_utf8();
    }
    text[start..]
        .char_indices()
        .find(|&(_, c)| class(c) != kind)
        .map_or(text.len(), |(index, _)| start + index)
}

pub(crate) fn word_left(text: &str, at: usize) -> usize {
    let head = text[..at].trim_end_matches([' ', '\t']);
    let Some(last) = head.chars().next_back() else {
        return 0;
    };
    let kind = class(last);
    if kind == Class::Other {
        return head.len() - last.len_utf8();
    }
    head.char_indices()
        .rev()
        .take_while(|&(_, c)| class(c) == kind)
        .last()
        .map_or(head.len(), |(index, _)| index)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Cjk,
    Word,
    Other,
}

fn class(c: char) -> Class {
    if crate::editor::is_cjk(c) {
        Class::Cjk
    } else if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Other
    }
}
