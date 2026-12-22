use super::{CLOSE, OPEN, PrivateSpan, private_spans};
use crate::document::SourceRange;
use crate::markup::{Elements, TextEdit, crosses, inside, line_pieces, strip, verify, wrap};

/// `ranges` 的內文是否全部已在防窺裡面。沒有內文時是 `false`。
pub fn is_private(text: &str, ranges: &[SourceRange]) -> bool {
    let elements = Elements::parse(text);
    let pieces = line_pieces(text, ranges, &elements);
    !pieces.is_empty()
        && pieces
            .iter()
            .all(|piece| covering(&elements.private, *piece).is_some())
}

/// 切換 `ranges` 的防窺：全部已在防窺裡時拿掉包住它們的標記（取消防窺），否則包成
/// `>!…!<`（碰到的既有防窺併成一段）。選取跨行時每一行各包一段。做不到時回傳 `None`。
pub fn toggle_private(text: &str, ranges: &[SourceRange]) -> Option<Vec<TextEdit>> {
    let elements = Elements::parse(text);
    let pieces = line_pieces(text, ranges, &elements);
    if pieces.is_empty() {
        return None;
    }
    let covered: Option<Vec<PrivateSpan>> = pieces
        .iter()
        .map(|piece| covering(&elements.private, *piece))
        .collect();
    if let Some(mut spans) = covered {
        spans.sort_by_key(|span| span.open);
        spans.dedup();
        return Some(
            spans
                .into_iter()
                .map(|span| strip(text, span.outer(), OPEN.len()))
                .collect(),
        );
    }
    let merged = merge(&pieces, &elements.private);
    if merged.iter().any(|piece| {
        elements
            .code
            .iter()
            .any(|code| crosses(*piece, *code) || inside(*piece, *code))
    }) {
        return None;
    }
    let edits: Vec<TextEdit> = merged
        .iter()
        .map(|piece| {
            let inner: Vec<SourceRange> = elements
                .private
                .iter()
                .map(|span| span.outer())
                .filter(|outer| inside(*outer, *piece))
                .collect();
            wrap(text, *piece, &inner, OPEN.len(), (OPEN, CLOSE))
        })
        .collect();
    verify(text, &edits, |after| {
        private_spans(after)
            .into_iter()
            .map(PrivateSpan::outer)
            .collect()
    })
    .then_some(edits)
}

fn covering(spans: &[PrivateSpan], piece: SourceRange) -> Option<PrivateSpan> {
    spans
        .iter()
        .find(|span| inside(piece, span.outer()))
        .copied()
}

fn merge(pieces: &[SourceRange], spans: &[PrivateSpan]) -> Vec<SourceRange> {
    let mut ranges: Vec<SourceRange> = pieces.to_vec();
    for span in spans {
        if pieces.iter().any(|piece| piece.overlaps(span.outer())) {
            ranges.push(span.outer());
        }
    }
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<SourceRange> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}
