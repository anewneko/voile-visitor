use std::ops::Range;

use crate::document::SourceRange;

pub(super) struct Line<'a> {
    pub(super) key: &'a str,
    pub(super) start: usize,
    pub(super) end: usize,
}

pub(super) fn split(text: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for piece in text.split_inclusive('\n') {
        let end = start + piece.len();
        let key = piece
            .strip_suffix('\n')
            .map_or(piece, |rest| rest.strip_suffix('\r').unwrap_or(rest));
        lines.push(Line { key, start, end });
        start = end;
    }
    lines
}

pub(super) fn span(lines: &[Line<'_>], range: Range<usize>, text_len: usize) -> SourceRange {
    match (lines.get(range.start), range.end.checked_sub(1)) {
        (Some(first), Some(last)) if !range.is_empty() => {
            SourceRange::new(first.start, lines[last].end)
        }
        (Some(first), _) => SourceRange::new(first.start, first.start),
        (None, _) => SourceRange::new(text_len, text_len),
    }
}
