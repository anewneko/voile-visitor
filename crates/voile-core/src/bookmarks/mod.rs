//! 書籤與閱讀紀錄：使用者個人的資料，存在設定目錄（[`crate::draft::config_dir`]）下的
//! `bookmarks.json` 與 `visits.json`，不放進書庫。
//!
//! 路徑一律是絕對路徑，比對方式同 [`crate::watch::same_path`]。文件在書庫內被移動或改名時，
//! 呼叫端用 [`BookmarkList::relocate`]、[`VisitLog::relocate`] 換成新路徑（依據是書庫的移動紀錄，
//! 見 [`crate::library::moves_after`]）；其他情況下不存在的路徑由呼叫端顯示為失效。

mod filter;
mod list;
mod store;
mod visits;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub use list::{Bookmark, BookmarkList};
pub use store::{BookmarkError, BookmarkStore};
pub use visits::{VISIT_LIMIT, Visit, VisitLog};

/// 現在的時間（Unix 秒），給 [`Bookmark::added`]、[`Visit::at`] 用。
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn display_title(path: &Path, title: Option<&str>) -> String {
    match title.map(str::trim).filter(|title| !title.is_empty()) {
        Some(title) => title.to_owned(),
        None => path.file_stem().map_or_else(
            || path.display().to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        ),
    }
}
