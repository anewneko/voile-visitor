use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::is_markdown_path;
use crate::language::localized;
use crate::watch::same_path;

/// 頁面的捲動位置：以區塊為準，不記像素，文件內容或視窗大小改變後仍大致正確。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScrollPosition {
    /// 畫面頂端的區塊在 `Document::blocks()` 中的位置。
    pub block: usize,
    /// 畫面頂端在該區塊內的偏移（邏輯像素）。
    pub within: f32,
}

/// 瀏覽歷史中的一頁。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// 文件路徑（絕對路徑）。
    pub path: PathBuf,
    /// 開啟時要跳到的錨點（不含 `#`）。
    pub anchor: Option<String>,
    /// 離開這一頁時的捲動位置；回到這一頁時優先於錨點。
    pub position: Option<ScrollPosition>,
    /// 是否經由文件內的連結到達。舊的瀏覽狀態沒有這個欄位時視為使用者自己開的。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub linked: bool,
    /// 是否為新分頁的歡迎頁（不是文件，`path` 為空路徑）；只會是歷史的第一頁。
    /// 舊的瀏覽狀態沒有這個欄位時視為文件。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blank: bool,
}

impl HistoryEntry {
    /// 使用者自己開的一頁（命令列、開啟對話框、拖放、網址列等），尚無捲動位置。
    pub fn new(path: PathBuf, anchor: Option<String>) -> Self {
        Self {
            path,
            anchor,
            position: None,
            linked: false,
            blank: false,
        }
    }

    /// 經由文件內的連結到達的一頁，尚無捲動位置。
    pub fn linked(path: PathBuf, anchor: Option<String>) -> Self {
        Self {
            linked: true,
            ..Self::new(path, anchor)
        }
    }

    /// 新分頁的歡迎頁：路徑是空的，不對應任何檔案。
    pub fn blank() -> Self {
        Self {
            blank: true,
            ..Self::new(PathBuf::new(), None)
        }
    }

    /// 這一頁能否當成 Markdown 開啟：使用者自己開的檔案一律可以，不看副檔名；
    /// 經由連結到達的只開 Markdown 副檔名（見 [`is_markdown_path`]）。
    pub fn is_openable(&self) -> bool {
        !self.linked || is_markdown_path(&self.path)
    }
}

/// 一個分頁的瀏覽歷史：至少有一頁，`current` 指向目前這一頁。
///
/// 往前走到新頁時，目前位置之後的頁面（「下一頁」）會被捨棄，與網頁瀏覽器相同。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "HistoryData", into = "HistoryData")]
pub struct History {
    entries: Vec<HistoryEntry>,
    current: usize,
}

#[derive(Serialize, Deserialize)]
struct HistoryData {
    entries: Vec<HistoryEntry>,
    current: usize,
}

/// 歷史資料不合法（例如讀入損毀的 session 檔）。
#[derive(Debug, Error, PartialEq, Eq)]
pub enum HistoryError {
    /// 沒有任何一頁。
    #[error("瀏覽歷史是空的")]
    Empty,
    /// 目前位置超出範圍。
    #[error("瀏覽歷史的目前位置 {current} 超出範圍（共 {len} 頁）")]
    CurrentOutOfRange {
        /// 目前位置。
        current: usize,
        /// 頁數。
        len: usize,
    },
}

localized! {
    HistoryError {
        Empty => { en: "The tab history is empty", ja: "タブの履歴が空です" },
        CurrentOutOfRange { current, len } => {
            en: "The current position in the tab history, {current}, is out of range (pages: \
                 {len})",
            ja: "タブの履歴の現在位置 {current} が範囲外です（全 {len} ページ）",
        },
    }
}

impl TryFrom<HistoryData> for History {
    type Error = HistoryError;

    fn try_from(data: HistoryData) -> Result<Self, HistoryError> {
        Self::from_parts(data.entries, data.current)
    }
}

impl From<History> for HistoryData {
    fn from(history: History) -> Self {
        Self {
            entries: history.entries,
            current: history.current,
        }
    }
}

impl History {
    /// 只有一頁的歷史。
    pub fn new(first: HistoryEntry) -> Self {
        Self {
            entries: vec![first],
            current: 0,
        }
    }

    /// 由各頁與目前位置組成歷史，並檢查是否合法。
    pub fn from_parts(entries: Vec<HistoryEntry>, current: usize) -> Result<Self, HistoryError> {
        if entries.is_empty() {
            return Err(HistoryError::Empty);
        }
        if current >= entries.len() {
            return Err(HistoryError::CurrentOutOfRange {
                current,
                len: entries.len(),
            });
        }
        Ok(Self { entries, current })
    }

    /// 所有頁面，由舊到新。
    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    /// 目前這一頁在 [`History::entries`] 中的位置。
    pub fn current_index(&self) -> usize {
        self.current
    }

    /// 目前這一頁。
    pub fn current(&self) -> &HistoryEntry {
        &self.entries[self.current]
    }

    /// 目前這一頁（可修改，例如記錄捲動位置）。
    pub fn current_mut(&mut self) -> &mut HistoryEntry {
        &mut self.entries[self.current]
    }

    /// 前往新的一頁：捨棄「下一頁」，新頁成為目前這一頁。
    pub fn push(&mut self, entry: HistoryEntry) {
        self.entries.truncate(self.current + 1);
        self.entries.push(entry);
        self.current = self.entries.len() - 1;
    }

    /// 文件被移動或改名後，把各頁中路徑是 `from` 的改成 `to`（比對方式同
    /// [`crate::watch::same_path`]），捲動位置、錨點照舊。`skip_current` 為 true 時不改目前這一頁；
    /// 新分頁的歡迎頁（[`HistoryEntry::blank`]）一律不改。回傳是否有任何一頁被改到。
    pub fn relocate(&mut self, from: &Path, to: &Path, skip_current: bool) -> bool {
        let mut changed = false;
        for (index, entry) in self.entries.iter_mut().enumerate() {
            if (skip_current && index == self.current)
                || entry.blank
                || !same_path(&entry.path, from)
            {
                continue;
            }
            entry.path = to.to_path_buf();
            changed = true;
        }
        changed
    }

    /// 文件內容被搬移、拆分或合併後，依 `remap` 把各頁的 (路徑, 錨點) 換到新位置。`remap` 對沒有
    /// 變動的頁回傳 `None`。換到別份文件的頁清掉捲動位置，改用新錨點定位；新分頁的歡迎頁不改。
    /// 回傳是否有任何一頁被改到。
    pub fn remap(
        &mut self,
        remap: impl Fn(&Path, Option<&str>) -> Option<(PathBuf, Option<String>)>,
    ) -> bool {
        self.remap_entries(remap, None)
    }

    /// 同 [`History::remap`]，但目前這一頁留在原文件：它的錨點被搬到別份文件時只清掉錨點（保留
    /// 捲動位置），同一份文件內的錨點變動照樣套用。給發動搬移、拆分或合併的分頁用。
    pub fn remap_staying(
        &mut self,
        remap: impl Fn(&Path, Option<&str>) -> Option<(PathBuf, Option<String>)>,
    ) -> bool {
        self.remap_entries(remap, Some(self.current))
    }

    fn remap_entries(
        &mut self,
        remap: impl Fn(&Path, Option<&str>) -> Option<(PathBuf, Option<String>)>,
        staying: Option<usize>,
    ) -> bool {
        let mut changed = false;
        for (index, entry) in self.entries.iter_mut().enumerate() {
            if entry.blank {
                continue;
            }
            let Some((path, anchor)) = remap(&entry.path, entry.anchor.as_deref()) else {
                continue;
            };
            if !same_path(&path, &entry.path) {
                if staying == Some(index) {
                    changed |= entry.anchor.take().is_some();
                    continue;
                }
                entry.position = None;
            }
            entry.path = path;
            entry.anchor = anchor;
            changed = true;
        }
        changed
    }

    /// 是否有上一頁。
    pub fn can_go_back(&self) -> bool {
        self.current > 0
    }

    /// 是否有下一頁。
    pub fn can_go_forward(&self) -> bool {
        self.current + 1 < self.entries.len()
    }

    /// 回到上一頁；沒有上一頁時不動並回傳 `None`。
    pub fn back(&mut self) -> Option<&HistoryEntry> {
        self.current = self.current.checked_sub(1)?;
        Some(self.current())
    }

    /// 前往下一頁；沒有下一頁時不動並回傳 `None`。
    pub fn forward(&mut self) -> Option<&HistoryEntry> {
        if !self.can_go_forward() {
            return None;
        }
        self.current += 1;
        Some(self.current())
    }
}
