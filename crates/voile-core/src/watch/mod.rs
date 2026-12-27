//! 檔案監看：已開啟的檔案被外部修改（例如 AI 直接編輯）時通知，並判斷該怎麼處理。
//!
//! [`Watcher`] 監看一個資料夾（只看這一層，或含所有子資料夾），把短時間內的多個事件合併後，
//! 一次回報變動過的路徑。收到通知後用 [`react`] 比對原檔內容，決定忽略、重新載入、提示衝突，
//! 或顯示檔案已不存在。

mod debounce;
mod observe;
mod react;
mod watcher;

#[cfg(test)]
mod tests;

use std::path::Path;

pub use observe::{Observation, observe};
pub use react::{Reaction, WatchError, react};
pub use watcher::{DEFAULT_DELAY, Depth, MAX_WAIT, Watcher};

/// 兩個路徑是否指向同一個檔案（Windows 不分大小寫，`/` 與 `\` 視為相同）。只比對文字，不讀取檔案系統。
pub fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        path_key(a) == path_key(b)
    } else {
        a == b
    }
}

pub(crate) fn path_key(path: &Path) -> String {
    if cfg!(windows) {
        path.to_string_lossy().replace('/', "\\").to_lowercase()
    } else {
        path.to_string_lossy().into_owned()
    }
}

/// [`Watcher`] 回報的路徑 `changed` 是否和已開啟的檔案 `file` 有關：同一個檔案，
/// 或是它所在的資料夾（事件遺失、需要全部重新檢查時，回報的是資料夾本身）。
pub fn concerns(changed: &Path, file: &Path) -> bool {
    same_path(changed, file) || file.parent().is_some_and(|dir| same_path(changed, dir))
}
