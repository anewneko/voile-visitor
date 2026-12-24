use std::ops::Range;

use super::places::{Places, leaf_of};
use super::scan::{Pair, is_escaped, pairs, substitute};
use super::{CLOSE, OPEN};
use crate::document::{Document, SourceRange};

/// `text` 中沒有生效的防窺，依位置排序：使用者寫了標記，但 MCP 讀得到內容。`text` 可以是整份
/// 文件（含 frontmatter）或一個區塊。只用來提醒，不影響防窺與遮蔽的判斷。
///
/// - 標題（含下一行緊接 `===`、`---` 而變成的標題）裡成對的標記：範圍含兩個標記。
/// - 漏寫結尾：`>!` 之後同一行（表格是同一格）沒有 `!<`，範圍從 `>!` 到該行（該格）結尾。
///   行首的 `>!` 會變成引言，也算；`> !` 是一般引言，不算。
///
/// 跳脫的 `\>!`、程式碼、HTML、連結網址、圖片說明、frontmatter 裡的，以及沒有內容的標記不算。
pub fn exposed_spans(text: &str) -> Vec<SourceRange> {
    if !text.contains(OPEN) {
        return Vec::new();
    }
    let pairs = pairs(text);
    let places = Places::parse(&substitute(text, &pairs));
    let mut exposed: Vec<SourceRange> = pairs
        .iter()
        .filter(|pair| pair.in_heading)
        .map(|pair| pair.span.outer())
        .collect();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        Line { text: line, start }.unclosed(&pairs, &places, &mut exposed);
        start += line.len();
    }
    exposed.sort_by_key(|range| range.start);
    exposed
}

/// 整份文件有幾處沒有生效的防窺。和畫面、[`super::redact`] 一樣逐區塊判斷，所以等於畫面上有警告的處數。
pub fn count_exposed(document: &Document) -> usize {
    document
        .blocks()
        .iter()
        .map(|block| exposed_spans(&document.source()[block.range().to_range()]).len())
        .sum()
}

struct Line<'a> {
    text: &'a str,
    start: usize,
}

impl Line<'_> {
    fn unclosed(&self, pairs: &[Pair], places: &Places, out: &mut Vec<SourceRange>) {
        let mut from = 0;
        while let Some(open) = self.text[from..].find(OPEN).map(|at| from + at) {
            from = open + OPEN.len();
            if let Some(end) = end_of_pair(pairs, self.start + open) {
                from = end - self.start;
                continue;
            }
            let Some(leaf) = self.leaf_of_open(open, places) else {
                continue;
            };
            let limit = self.limit(from, pairs, places);
            let close = self.close_within(from..limit, leaf, places);
            let end = close.unwrap_or_else(|| from + self.text[from..limit].trim_end().len());
            let has_content = !self.text[from..end].trim().is_empty();
            let end = close.map_or(end, |close| close + CLOSE.len());
            if has_content {
                out.push(SourceRange::new(self.start + open, self.start + end));
            }
            from = end;
        }
    }

    fn leaf_of_open(&self, open: usize, places: &Places) -> Option<usize> {
        if is_escaped(self.text, open) {
            return None;
        }
        let at = self.start + open;
        let leaf = leaf_of(&places.text, at + 1..at + OPEN.len())?;
        let opened_in_text = leaf_of(&places.text, at..at + 1);
        let belongs = opened_in_text.map_or_else(|| !places.is_raw(at), |found| found == leaf);
        belongs.then_some(leaf)
    }

    fn close_within(&self, range: Range<usize>, leaf: usize, places: &Places) -> Option<usize> {
        self.text[range.clone()]
            .match_indices(CLOSE)
            .map(|(at, _)| range.start + at)
            .find(|close| {
                let at = self.start + close;
                !is_escaped(self.text, *close) && leaf_of(&places.text, at..at + 1) == Some(leaf)
            })
    }

    fn limit(&self, from: usize, pairs: &[Pair], places: &Places) -> usize {
        let at = self.start + from;
        let next = pairs.partition_point(|pair| pair.span.open < at);
        let next_pair = pairs.get(next).map(|pair| pair.span.open);
        [next_pair, places.cell_end(at - 1)]
            .into_iter()
            .flatten()
            .map(|end| end - self.start)
            .fold(self.text.len(), usize::min)
    }
}

fn end_of_pair(pairs: &[Pair], at: usize) -> Option<usize> {
    let index = pairs.partition_point(|pair| pair.span.open <= at);
    let outer = pairs.get(index.checked_sub(1)?)?.span.outer();
    outer.contains(at).then_some(outer.end)
}
