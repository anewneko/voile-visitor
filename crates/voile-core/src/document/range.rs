use std::ops::Range;

/// 原始 UTF-8 文字中的位元組範圍 `start..end`（不含 `end`）。
///
/// 由 [`Document`](super::Document) 產生的範圍，兩端一定落在字元邊界上。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SourceRange {
    /// 起點位元組偏移（含）。
    pub start: usize,
    /// 終點位元組偏移（不含）。
    pub end: usize,
}

impl SourceRange {
    /// 建立範圍。`start` 大於 `end` 時兩者對調，確保範圍有效。
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start: start.min(end),
            end: start.max(end),
        }
    }

    /// 長度（位元組）。
    pub fn len(self) -> usize {
        self.end - self.start
    }

    /// 是否為空範圍。
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// `offset` 是否落在 `start..end` 之內（不含 `end`）。
    pub fn contains(self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }

    /// 與另一個範圍是否有重疊的位元組。
    pub fn overlaps(self, other: SourceRange) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// 轉成標準函式庫的 `Range`，可直接用來切字串。
    pub fn to_range(self) -> Range<usize> {
        self.start..self.end
    }
}

impl From<Range<usize>> for SourceRange {
    fn from(range: Range<usize>) -> Self {
        Self::new(range.start, range.end)
    }
}

impl From<SourceRange> for Range<usize> {
    fn from(range: SourceRange) -> Self {
        range.to_range()
    }
}
