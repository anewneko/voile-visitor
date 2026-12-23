use serde::{Deserialize, Serialize};

use crate::document::Document;
use crate::draft::ContentHash;
use crate::link::{ScrollPosition, anchors, find_anchor};

/// 文件中一個區塊的位置，以內容定位：重新開檔、或檔案被修改後，仍能找回同一個區塊或它附近。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// 區塊在 [`Document::blocks`] 中的位置（記錄當時）。
    pub block: usize,
    /// 區塊所在章節的標題錨點（區塊本身或它之前最近的標題）；在第一個標題之前時為 `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// 區塊與該標題相差幾個區塊；沒有標題時等於 `block`。
    #[serde(default)]
    pub from_anchor: usize,
    /// 區塊原始文字的雜湊值，用來辨認內容沒變的區塊。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<ContentHash>,
}

/// [`Place::locate`] 的結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
    /// 找到的區塊在 [`Document::blocks`] 中的位置。
    pub block: usize,
    /// 區塊內容與記錄時相同（區塊內的偏移仍然可用）。
    pub same: bool,
}

impl Place {
    /// 記錄第 `block` 個區塊的位置；超出範圍時為 `None`。
    pub fn capture(document: &Document, block: usize) -> Option<Self> {
        let fingerprint = fingerprint(document, block)?;
        let section = anchors(document)
            .into_iter()
            .take_while(|anchor| anchor.block <= block)
            .last();
        let (anchor, from_anchor) = match section {
            Some(anchor) => (Some(anchor.name), block - anchor.block),
            None => (None, block),
        };
        Some(Self {
            block,
            anchor,
            from_anchor,
            fingerprint: Some(fingerprint),
        })
    }

    /// 在（可能已被修改的）文件中找回這個位置；文件沒有任何區塊時為 `None`。
    ///
    /// 先由章節標題與相對位置推出預期的位置（找不到標題時用原位置，超出時取最後一個區塊），
    /// 再找內容相同、離預期位置最近的區塊；都沒有時用預期的位置。
    pub fn locate(&self, document: &Document) -> Option<Located> {
        let last = document.blocks().len().checked_sub(1)?;
        let same = |index: usize| {
            self.fingerprint.is_some() && fingerprint(document, index) == self.fingerprint
        };
        let expected = self.expected(document, last);
        let nearest = (0..=last)
            .filter(|&index| same(index))
            .min_by_key(|&index| index.abs_diff(expected));
        Some(match nearest {
            Some(block) => Located { block, same: true },
            None => Located {
                block: expected,
                same: false,
            },
        })
    }

    fn expected(&self, document: &Document, last: usize) -> usize {
        let Some(heading) = self
            .anchor
            .as_deref()
            .and_then(|anchor| find_anchor(document, anchor))
        else {
            return self.block.min(last);
        };
        let section_end = anchors(document)
            .into_iter()
            .map(|anchor| anchor.block)
            .find(|&block| block > heading)
            .map_or(last, |next| next - 1);
        heading.saturating_add(self.from_anchor).min(section_end)
    }
}

pub(super) fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn fingerprint(document: &Document, block: usize) -> Option<ContentHash> {
    let range = document.blocks().get(block)?.range();
    Some(ContentHash::of(&document.source()[range.to_range()]))
}

/// 閱讀位置：畫面頂端的區塊與區塊內的偏移。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewPlace {
    /// 畫面頂端的區塊。
    #[serde(flatten)]
    pub place: Place,
    /// 畫面頂端在該區塊內的偏移（邏輯像素）。
    pub within: f32,
}

impl ViewPlace {
    /// 由捲動位置記錄閱讀位置；區塊超出範圍時為 `None`。
    pub fn capture(document: &Document, position: ScrollPosition) -> Option<Self> {
        Some(Self {
            place: Place::capture(document, position.block)?,
            within: finite_or_zero(position.within),
        })
    }

    /// 在文件中找回捲動位置。區塊內容變了時從區塊頂端開始；文件沒有區塊時為 `None`。
    pub fn locate(&self, document: &Document) -> Option<ScrollPosition> {
        let located = self.place.locate(document)?;
        Some(ScrollPosition {
            block: located.block,
            within: if located.same { self.within } else { 0.0 },
        })
    }
}

/// 編輯中的游標位置：所在區塊與區塊內的位元組偏移。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorPlace {
    /// 游標所在的區塊（游標落在區塊之間時取前一個區塊）。
    #[serde(flatten)]
    pub place: Place,
    /// 游標與區塊開頭相差的位元組數。
    pub offset: usize,
}

impl CursorPlace {
    /// 由原始文字中的位元組偏移記錄游標；文件沒有區塊時為 `None`。
    pub fn capture(document: &Document, cursor: usize) -> Option<Self> {
        let blocks = document.blocks();
        let block = blocks
            .partition_point(|block| block.range().start <= cursor)
            .saturating_sub(1);
        let start = blocks.get(block)?.range().start;
        Some(Self {
            place: Place::capture(document, block)?,
            offset: cursor.saturating_sub(start),
        })
    }

    /// 在文件中找回游標的位元組偏移（落在字元邊界上）。游標在區塊後面的空行時放在區塊結尾，
    /// 區塊內容變了時放在區塊開頭；文件沒有區塊時為 `None`。
    pub fn locate(&self, document: &Document) -> Option<usize> {
        self.locate_within(document, false)
    }

    /// 和 [`locate`](Self::locate) 相同，但游標在區塊後面的空行時留在原來的那一行。
    pub fn locate_exactly(&self, document: &Document) -> Option<usize> {
        self.locate_within(document, true)
    }

    fn locate_within(&self, document: &Document, gap: bool) -> Option<usize> {
        let located = self.place.locate(document)?;
        let blocks = document.blocks();
        let range = blocks[located.block].range();
        if !located.same {
            return Some(range.start);
        }
        let limit = match blocks.get(located.block + 1) {
            _ if !gap => range.end,
            Some(next) => next.range().start,
            None => document.source().len(),
        };
        let mut offset = range.start.saturating_add(self.offset).min(limit);
        while !document.source().is_char_boundary(offset) {
            offset -= 1;
        }
        Some(offset)
    }
}
