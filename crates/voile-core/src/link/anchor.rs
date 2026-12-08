use std::collections::HashMap;

use crate::document::Document;

const CONNECTOR_PUNCTUATION: [char; 10] = [
    '_', '\u{203F}', '\u{2040}', '\u{2054}', '\u{FE33}', '\u{FE34}', '\u{FE4D}', '\u{FE4E}',
    '\u{FE4F}', '\u{FF3F}',
];

const COMBINING_MARKS: [(char, char); 6] = [
    ('\u{0300}', '\u{036F}'),
    ('\u{1AB0}', '\u{1AFF}'),
    ('\u{1DC0}', '\u{1DFF}'),
    ('\u{20D0}', '\u{20FF}'),
    ('\u{FE20}', '\u{FE2F}'),
    ('\u{3099}', '\u{309A}'),
];

/// 依 GitHub 規則把標題文字轉成錨點（不處理重複）：
/// 轉小寫、移除標點與符號（保留文字、數字、`-`、`_`）、每個空白換成 `-`。中文等文字保留。
pub fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| is_kept(c))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn is_kept(c: char) -> bool {
    c.is_alphanumeric()
        || c == '-'
        || c == ' '
        || CONNECTOR_PUNCTUATION.contains(&c)
        || COMBINING_MARKS
            .iter()
            .any(|&(first, last)| (first..=last).contains(&c))
}

/// 依序為同一份文件的標題產生不重複的錨點：重複的錨點依序加上 `-1`、`-2`。
#[derive(Debug, Clone, Default)]
pub struct AnchorGenerator {
    occurrences: HashMap<String, usize>,
}

impl AnchorGenerator {
    /// 建立空的產生器（每份文件一個）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 下一個標題的錨點。
    pub fn next(&mut self, heading_text: &str) -> String {
        let base = slug(heading_text);
        let mut anchor = base.clone();
        while self.occurrences.contains_key(&anchor) {
            let count = self.occurrences.entry(base.clone()).or_insert(0);
            *count += 1;
            anchor = format!("{base}-{count}");
        }
        self.occurrences.insert(anchor.clone(), 0);
        anchor
    }
}

/// 文件中一個標題的錨點。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    /// 標題區塊在 [`Document::blocks`] 中的位置。
    pub block: usize,
    /// 錨點（不含 `#`）。
    pub name: String,
}

/// 依文件順序列出所有標題的錨點。
pub fn anchors(document: &Document) -> Vec<Anchor> {
    let mut generator = AnchorGenerator::new();
    document
        .blocks()
        .iter()
        .enumerate()
        .filter_map(|(block, item)| {
            item.heading_text().map(|text| Anchor {
                block,
                name: generator.next(text),
            })
        })
        .collect()
}

/// 找出錨點指向的標題區塊位置。
///
/// 先找完全相同的錨點；找不到時把 `fragment` 當成標題文字轉成錨點再找一次，
/// 所以 `#Installation`、`#安裝 步驟` 這類未照規則寫的連結也能對到。
pub fn find_anchor(document: &Document, fragment: &str) -> Option<usize> {
    let all = anchors(document);
    let exact = all.iter().find(|anchor| anchor.name == fragment);
    let loose = || {
        let wanted = slug(fragment);
        all.iter().find(|anchor| anchor.name == wanted)
    };
    exact.or_else(loose).map(|anchor| anchor.block)
}
