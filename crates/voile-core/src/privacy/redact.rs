use std::borrow::Cow;

use super::places::Places;
use super::scan::{has_markers, private_spans, substitute};
use super::{CLOSE, OPEN, REDACTED};
use crate::document::{Document, SourceRange};

/// 把防窺的內容換成 [`REDACTED`]，保留標記，其他部分逐位元組不變。沒有要遮蔽的內容時不複製。
///
/// 遮蔽的範圍比 [`super::private_spans`] 大：
/// - 程式碼（行內與區塊）與圖片說明裡同一行成對的 `>!…!<` 也遮蔽，畫面上則照原文顯示。
/// - 畫面是逐區塊解析的，所以除了整份文件，也把每個區塊單獨解析一次，兩者取聯集：
///   只要畫面上會顯示成防窺，這裡一定遮蔽。
pub fn redact(text: &str) -> Cow<'_, str> {
    if !has_markers(text) {
        return Cow::Borrowed(text);
    }
    let mut hidden = hidden_ranges(text, 0);
    for block in Document::new(text).blocks() {
        let range = block.range();
        let source = &text[range.to_range()];
        if has_markers(source) {
            hidden.extend(hidden_ranges(source, range.start));
        }
    }
    replace(text, hidden)
}

/// 遮蔽已經去掉行內標記的一行文字（例如標題的純文字）。這種文字分不出跳脫、程式碼裡的標記，
/// 所以從第一個 `>!` 到最後一個 `!<` 全部遮蔽，寧可多遮。
pub fn redact_plain(text: &str) -> Cow<'_, str> {
    let content = text.find(OPEN).zip(text.rfind(CLOSE));
    let hidden = content
        .map(|(open, close)| (open + OPEN.len(), close))
        .filter(|(start, end)| start < end)
        .map(|(start, end)| SourceRange::new(start, end));
    replace(text, hidden.into_iter().collect())
}

fn hidden_ranges(text: &str, offset: usize) -> Vec<SourceRange> {
    let spans = private_spans(text);
    let places = Places::parse(&substitute(text, &spans));
    let mut hidden: Vec<SourceRange> = spans.into_iter().map(super::PrivateSpan::content).collect();
    for range in places.verbatim {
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

fn replace(text: &str, mut hidden: Vec<SourceRange>) -> Cow<'_, str> {
    if hidden.is_empty() {
        return Cow::Borrowed(text);
    }
    hidden.sort_by_key(|range| range.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut ranges = hidden.into_iter().peekable();
    while let Some(mut range) = ranges.next() {
        while let Some(next) = ranges.next_if(|next| next.start < range.end) {
            range.end = range.end.max(next.end);
        }
        out.push_str(&text[at..range.start]);
        out.push_str(REDACTED);
        at = range.end;
    }
    out.push_str(&text[at..]);
    Cow::Owned(out)
}
