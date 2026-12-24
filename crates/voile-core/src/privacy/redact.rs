use std::borrow::Cow;

use super::places::Places;
use super::scan::{has_markers, pairs, substitute};
use super::{CLOSE, OPEN, REDACTED};
use crate::document::{Document, SourceRange};

/// 把防窺的內容換成 [`REDACTED`]，保留標記，其他部分逐位元組不變。沒有要遮蔽的內容時不複製。
///
/// 遮蔽的範圍比 [`super::private_spans`] 大：
/// - 程式碼（行內與區塊）與圖片說明裡同一行成對的 `>!…!<` 也遮蔽，畫面上則照原文顯示。
///   標題裡的除外：標題不能使用防窺，整個標題都照原文回傳。
/// - 畫面是逐區塊解析的，所以除了整份文件，也把每個區塊單獨解析一次，兩者取聯集：
///   只要畫面上會顯示成防窺，這裡一定遮蔽。
pub fn redact(text: &str) -> Cow<'_, str> {
    let hidden = concealed(text);
    if hidden.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for range in hidden {
        out.push_str(&text[at..range.start]);
        out.push_str(REDACTED);
        at = range.end;
    }
    out.push_str(&text[at..]);
    Cow::Owned(out)
}

pub(super) fn concealed(text: &str) -> Vec<SourceRange> {
    if !has_markers(text) {
        return Vec::new();
    }
    let mut hidden = hidden_ranges(text, 0);
    for block in Document::new(text).blocks() {
        let range = block.range();
        let source = &text[range.to_range()];
        if has_markers(source) {
            hidden.extend(hidden_ranges(source, range.start));
        }
    }
    merge(hidden)
}

fn hidden_ranges(text: &str, offset: usize) -> Vec<SourceRange> {
    let pairs = pairs(text);
    let places = Places::parse(&substitute(text, &pairs));
    let mut hidden: Vec<SourceRange> = pairs
        .into_iter()
        .filter(|pair| !pair.in_heading)
        .map(|pair| pair.span.content())
        .collect();
    for range in &places.verbatim {
        if places.is_in_heading(range) {
            continue;
        }
        verbatim_pairs(&text[range.clone()], range.start, &mut hidden);
    }
    hidden
        .into_iter()
        .map(|range| SourceRange::new(range.start + offset, range.end + offset))
        .collect()
}

fn verbatim_pairs(source: &str, offset: usize, out: &mut Vec<SourceRange>) {
    let mut line_start = offset;
    for line in source.split_inclusive('\n') {
        let mut from = 0;
        while let Some(open) = line[from..].find(OPEN) {
            let start = from + open + OPEN.len();
            let Some(end) = verbatim_close(line, start) else {
                break;
            };
            if !line[start..end].trim().is_empty() {
                out.push(SourceRange::new(line_start + start, line_start + end));
            }
            from = end + CLOSE.len();
        }
        line_start += line.len();
    }
}

fn verbatim_close(line: &str, start: usize) -> Option<usize> {
    let closes = || line[start..].match_indices(CLOSE).map(|(at, _)| start + at);
    closes()
        .find(|at| !line[..*at].ends_with('\\'))
        .or_else(|| closes().last())
}

fn merge(mut hidden: Vec<SourceRange>) -> Vec<SourceRange> {
    hidden.sort_by_key(|range| range.start);
    let mut merged: Vec<SourceRange> = Vec::with_capacity(hidden.len());
    for range in hidden {
        match merged.last_mut() {
            Some(last) if range.start < last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}
