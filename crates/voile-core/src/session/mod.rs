//! 延續上次瀏覽：視窗、分頁、各分頁的瀏覽歷史、閱讀位置與游標，存成設定目錄下的 `session.json`。
//!
//! 閱讀位置以內容定位（所在標題的錨點、區塊序號、區塊內容的雜湊），檔案在關閉期間被修改時
//! 仍能大致回到原處。像素與 `BlockId` 都不存。

mod outline;
mod place;
mod store;
mod window;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::link::History;

pub use outline::{OutlineNode, OutlineTabState};
pub use place::{CursorPlace, Located, Place, ViewPlace};
pub use store::{SessionError, SessionStore};
pub use window::{WindowState, WindowTracker};

/// 上次離開時的瀏覽狀態。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Session {
    /// 視窗大小與位置；從未得知時為 `None`。
    #[serde(default)]
    pub window: Option<WindowState>,
    /// 開啟的分頁，依分頁列順序。
    #[serde(default)]
    pub tabs: Vec<TabState>,
    /// 目前分頁在 [`Session::tabs`] 中的位置。
    #[serde(default)]
    pub active: Option<usize>,
    /// 是否使用深色主題；舊檔沒有這個欄位時為淺色。
    #[serde(default)]
    pub dark: bool,
    /// 書庫分頁；沒有開時為 `None`，也不寫出。舊檔沒有這個欄位時為沒有開。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<LibraryTabState>,
    /// 搜尋分頁；沒有開時為 `None`，也不寫出。舊檔沒有這個欄位時為沒有開。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<SearchTabState>,
    /// 文件頁面最後的「反向連結」區塊是否收合（所有分頁共用）；舊檔沒有這個欄位時為展開，展開時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub backlinks_collapsed: bool,
    /// 書籤與閱讀紀錄分頁；沒有開時為 `None`，也不寫出。舊檔沒有這個欄位時為沒有開。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bookmarks: Option<BookmarkTabState>,
    /// 書庫檔案樹側欄；舊檔沒有這個欄位時為顯示、書庫展開、資料夾收合，和預設相同時不寫出。
    #[serde(default, skip_serializing_if = "SidebarState::is_default")]
    pub sidebar: SidebarState,
    /// 跨文件大綱分頁；沒有開時為 `None`，也不寫出。舊檔沒有這個欄位時為沒有開。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<OutlineTabState>,
    /// 閱讀區的字級縮放倍率（百分比，所有分頁共用）；100% 時為 `None`，也不寫出。
    /// 舊檔沒有這個欄位時為 100%。範圍與步進由 app 決定，讀到超出範圍的值時由 app 修正。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<u16>,
}

/// 書庫檔案樹側欄的狀態。書庫根節點預設展開，資料夾預設收合，所以只記和預設不同的節點。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SidebarState {
    /// 是否隱藏側欄；顯示時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// 展開的資料夾（絕對路徑）；沒有時不寫出。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expanded: Vec<PathBuf>,
    /// 收合的書庫根目錄；沒有時不寫出。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<PathBuf>,
}

impl SidebarState {
    /// 是否和預設相同（顯示側欄、書庫展開、資料夾收合）。
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// 書籤與閱讀紀錄分頁的位置與顯示的清單。和書庫分頁一樣不放在 [`Session::tabs`] 裡。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkTabState {
    /// 在分頁列中的位置，把所有特殊分頁都算進去（0 是最左邊）；超過分頁數時放在最後。
    pub position: usize,
    /// 是否為目前分頁；是的話 [`Session::active`] 為 `None`。不是時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
    /// 顯示閱讀紀錄（否則顯示書籤）；顯示書籤時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub visits: bool,
}

/// 書庫分頁的位置。書庫分頁不是文件，所以不放在 [`Session::tabs`] 裡。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryTabState {
    /// 在分頁列中的位置，把書庫分頁本身算進去（0 是最左邊）；超過分頁數時放在最後。
    pub position: usize,
    /// 是否為目前分頁；是的話 [`Session::active`] 為 `None`。不是時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
}

/// 搜尋分頁的位置與查詢。和書庫分頁一樣不放在 [`Session::tabs`] 裡；重開時重新查詢。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchTabState {
    /// 在分頁列中的位置，把書庫分頁與搜尋分頁都算進去（0 是最左邊）；超過分頁數時放在最後。
    pub position: usize,
    /// 是否為目前分頁；是的話 [`Session::active`] 為 `None`。不是時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
    /// 查詢文字。
    #[serde(default)]
    pub text: String,
    /// 只搜尋這個書庫（以根目錄記錄）；搜尋全部書庫時為 `None`，也不寫出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<PathBuf>,
    /// 篩選的標籤（文件要全部都有）；沒有篩選時為空，也不寫出。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// 是否包含已歸檔的文件；不包含時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
}

/// 一個分頁的狀態。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabState {
    /// 瀏覽歷史（含上一頁、下一頁各頁的捲動位置）。
    pub history: History,
    /// 目前這一頁的閱讀位置（以內容定位）；文件沒有載入時為 `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ViewPlace>,
    /// 正在編輯時游標的位置；沒有在編輯時為 `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<CursorPlace>,
    /// 是否鎖定編輯；舊檔沒有這個欄位時為未鎖定，未鎖定時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl TabState {
    /// 只有瀏覽歷史、沒有閱讀位置與游標的分頁。
    pub fn new(history: History) -> Self {
        Self {
            history,
            view: None,
            cursor: None,
            locked: false,
        }
    }
}

impl Session {
    /// 目前分頁的位置；超出範圍時為 `None`。
    pub fn active_index(&self) -> Option<usize> {
        self.active.filter(|&index| index < self.tabs.len())
    }
}
