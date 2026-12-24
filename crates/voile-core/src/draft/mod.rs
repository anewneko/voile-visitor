//! 存檔與草稿：安全寫檔、原檔雜湊比對、未存編輯的草稿。
//!
//! 寫入使用者檔案一律「寫暫存檔再改名」。存檔前比對原檔的雜湊值，原檔在開始編輯後被外部修改時
//! 回傳衝突，不直接覆蓋。未存的編輯存成草稿，放在應用程式設定目錄，以文件路徑對應。

mod hash;
mod save;
mod store;
mod write;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

pub use hash::ContentHash;
pub use save::{SaveError, current_hash, save, save_anyway};
pub use store::{Draft, DraftError, DraftStore, Recovery};
pub(crate) use write::replace_with;
pub use write::write_atomically;

/// 覆寫設定目錄的環境變數（測試、可攜版使用）。
pub const CONFIG_DIR_VAR: &str = "VOILE_CONFIG_DIR";

const APP_DIR: &str = "voile-visitor";
const DRAFT_DIR: &str = "drafts";

/// 應用程式設定目錄：環境變數 [`CONFIG_DIR_VAR`] 有值時用它，否則是系統設定目錄下的
/// `voile-visitor`（Windows 為 `%APPDATA%\voile-visitor`）。找不到時為 `None`。
pub fn config_dir() -> Option<PathBuf> {
    match std::env::var_os(CONFIG_DIR_VAR) {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => dirs::config_dir().map(|dir| dir.join(APP_DIR)),
    }
}

impl DraftStore {
    /// 設定目錄下的 `drafts` 資料夾（見 [`config_dir`]）。
    pub fn in_config_dir() -> Option<Self> {
        config_dir().map(|dir| Self::new(dir.join(DRAFT_DIR)))
    }
}
