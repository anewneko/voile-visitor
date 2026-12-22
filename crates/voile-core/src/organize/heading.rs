use std::ops::Range;

use crate::document::{BlockKind, Document};

/// 標題區塊的層級；不是標題時為 `None`。
pub(crate) fn level_of(document: &Document, block: usize) -> Option<u8> {
    match document.blocks().get(block)?.kind() {
        BlockKind::Heading { level } => Some(level),
        _ => None,
    }
}

/// 從標題區塊 `heading` 開始的一節：到下一個同層或更高層的標題之前（含子標題），以區塊序號表示。
/// `heading` 不是標題時回傳空範圍。
pub fn section(document: &Document, heading: usize) -> Range<usize> {
    let Some(level) = level_of(document, heading) else {
        return heading..heading;
    };
    let end = (heading + 1..document.blocks().len())
        .find(|&block| level_of(document, block).is_some_and(|other| other <= level))
        .unwrap_or(document.blocks().len());
    heading..end
}

/// 區塊 `block` 所在的那一節的標題（區塊本身或它之前最近的標題）；在第一個標題之前時為 `None`。
pub fn enclosing_heading(document: &Document, block: usize) -> Option<usize> {
    (0..=block.min(document.blocks().len().checked_sub(1)?))
        .rev()
        .find(|&index| level_of(document, index).is_some())
}

/// 文件中出現過的標題層級與各層的標題數，由高層（1）到低層。
pub fn heading_levels(document: &Document) -> Vec<(u8, usize)> {
    let mut counts = [0usize; 6];
    for block in 0..document.blocks().len() {
        if let Some(level) = level_of(document, block) {
            counts[usize::from(level.clamp(1, 6)) - 1] += 1;
        }
    }
    (1u8..=6)
        .zip(counts)
        .filter(|(_, count)| *count > 0)
        .collect()
}

/// 拆分時預設的層級：出現兩次以上的最高層；沒有時是出現過的最高層。沒有標題時為 `None`。
pub fn default_split_level(document: &Document) -> Option<u8> {
    let levels = heading_levels(document);
    levels
        .iter()
        .find(|(_, count)| *count >= 2)
        .or(levels.first())
        .map(|(level, _)| *level)
}

pub(crate) fn relevel(
    document: &Document,
    blocks: Range<usize>,
    change: impl Fn(u8) -> u8,
) -> String {
    let source = document.source();
    let all = document.blocks();
    let (Some(first), Some(last)) = (
        all.get(blocks.start),
        blocks.end.checked_sub(1).and_then(|end| all.get(end)),
    ) else {
        return String::new();
    };
    let mut text = String::new();
    let mut at = first.range().start;
    for block in &all[blocks] {
        let BlockKind::Heading { level } = block.kind() else {
            continue;
        };
        let wanted = change(level).clamp(1, 6);
        if wanted == level {
            continue;
        }
        let range = block.range();
        text.push_str(&source[at..range.start]);
        text.push_str(&with_level(&source[range.to_range()], wanted));
        at = range.end;
    }
    text.push_str(&source[at..last.range().end]);
    text
}

fn with_level(heading: &str, level: u8) -> String {
    let marks = "#".repeat(usize::from(level));
    let indent = heading.len() - heading.trim_start_matches(' ').len();
    let rest = &heading[indent..];
    if rest.starts_with('#') {
        let after = rest.trim_start_matches('#');
        return format!("{}{marks}{after}", &heading[..indent]);
    }
    let lines: Vec<&str> = heading.lines().collect();
    let content = lines
        .split_last()
        .map_or_default(|(_, content)| content)
        .iter()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join(" ");
    format!("{marks} {content}")
}

#[cfg(test)]
mod tests {
    use super::with_level;

    #[test]
    fn changes_the_marks_of_atx_headings() {
        assert_eq!(with_level("## 安裝 ##", 1), "# 安裝 ##");
        assert_eq!(with_level("  # 甲", 3), "  ### 甲");
    }

    #[test]
    fn rewrites_setext_headings_as_atx() {
        assert_eq!(with_level("甲\n乙\r\n===", 2), "## 甲 乙");
        assert_eq!(with_level("標題\n---", 1), "# 標題");
    }
}
