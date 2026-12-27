//! 檢查路徑，以及測試用的慢速磁碟。
//!
//! 會讀寫文件與設定檔的函式先呼叫 `reach`。平常它什麼也不做；開啟 `slow-disk` feature
//! （只有測試會開）時，測試可以用 `SlowDisk` 讓指定資料夾變慢，並查出是哪個執行緒在讀寫。

#[cfg(feature = "slow-disk")]
mod slow;

#[cfg(test)]
mod tests;

use std::path::Path;

#[cfg(feature = "slow-disk")]
pub use slow::SlowDisk;

/// 路徑目前指到什麼。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    /// 資料夾。
    Folder,
    /// 檔案。
    File,
    /// 不存在，或無法存取。
    Missing,
}

/// 查出 `path` 是資料夾、檔案，還是不存在（符號連結看它的目標）。
pub fn path_kind(path: &Path) -> PathKind {
    reach(path);
    match std::fs::metadata(path) {
        Ok(found) if found.is_dir() => PathKind::Folder,
        Ok(_) => PathKind::File,
        Err(_) => PathKind::Missing,
    }
}

#[cfg(feature = "slow-disk")]
pub(crate) fn reach(path: &Path) {
    slow::reach(path);
}

#[cfg(not(feature = "slow-disk"))]
pub(crate) fn reach(_path: &Path) {}
