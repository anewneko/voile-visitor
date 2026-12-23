use super::elements::Elements;
use crate::document::SourceRange;

pub(crate) fn line_pieces(
    text: &str,
    ranges: &[SourceRange],
    elements: &Elements,
) -> Vec<SourceRange> {
    let mut pieces = Vec::new();
    for range in ranges {
        let range = clamp(text, *range);
        let mut line_start = range.start;
        for line in text[range.to_range()].split_inclusive('\n') {
            let line_range = SourceRange::new(line_start, line_start + line.len());
            line_start = line_range.end;
            if let Some(piece) = piece_on_line(text, line_range, elements) {
                pieces.push(piece);
            }
        }
    }
    pieces.sort_by_key(|piece| piece.start);
    pieces.dedup();
    pieces
}

fn clamp(text: &str, range: SourceRange) -> SourceRange {
    let floor = |mut at: usize| {
        at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    SourceRange::new(floor(range.start), floor(range.end))
}

fn piece_on_line(text: &str, line: SourceRange, elements: &Elements) -> Option<SourceRange> {
    let touching: Vec<SourceRange> = elements
        .content
        .iter()
        .filter(|content| content.overlaps(line))
        .copied()
        .collect();
    let first = touching.iter().map(|content| content.start).min()?;
    let last = touching.iter().map(|content| content.end).max()?;
    let mut start = line.start.max(first);
    let mut end = line.end.min(last);
    for code in &elements.code {
        if code.start < start && start < code.end {
            start = code.start;
        }
        if code.start < end && end < code.end {
            end = code.end;
        }
    }
    let piece = &text[start..end];
    let leading = piece.len() - piece.trim_start().len();
    let trailing = piece.len() - piece.trim_end().len();
    (leading < piece.len()).then(|| SourceRange::new(start + leading, end - trailing))
}
