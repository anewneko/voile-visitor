use crate::document::SourceRange;

/// `text` 中所有詞出現的位置，依位置排序；互相重疊的合成一段。英文不分大小寫（只限 ASCII）。
///
/// 位置是 `text` 的位元組範圍，都落在字元邊界上。
pub fn find_terms(text: &str, terms: &[String]) -> Vec<SourceRange> {
    let ranges = terms
        .iter()
        .flat_map(|term| {
            occurrences(text, term)
                .into_iter()
                .map(move |start| SourceRange::new(start, start + term.len()))
        })
        .collect();
    merge(ranges)
}

pub(crate) fn merge(mut ranges: Vec<SourceRange>) -> Vec<SourceRange> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut merged: Vec<SourceRange> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

pub(crate) fn occurrences(text: &str, term: &str) -> Vec<usize> {
    if term.is_empty() {
        return Vec::new();
    }
    if term.bytes().any(|byte| byte.is_ascii_alphabetic()) {
        let lowered = text.to_ascii_lowercase();
        let term = term.to_ascii_lowercase();
        lowered.match_indices(&term).map(|(at, _)| at).collect()
    } else {
        text.match_indices(term).map(|(at, _)| at).collect()
    }
}

pub(crate) fn contains(text: &str, term: &str) -> bool {
    if term.bytes().any(|byte| byte.is_ascii_alphabetic()) {
        text.to_ascii_lowercase()
            .contains(&term.to_ascii_lowercase())
    } else {
        text.contains(term)
    }
}
