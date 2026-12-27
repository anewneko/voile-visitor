use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::disk::reach;
use crate::draft::ContentHash;
use crate::language::localized;

/// 已開啟的文件在檔案變動後該怎麼處理（見 [`react`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reaction {
    /// 內容和目前編輯所依據的原檔相同（例如自己剛存檔），不用處理。
    Ignore,
    /// 沒有未存變更：換成檔案的新內容。
    Reload(String),
    /// 有未存變更，檔案又被外部修改：要讓使用者選擇保留哪一份。
    Conflict,
    /// 檔案已被刪除、移動或改名。
    Missing,
}

/// 監看或檢查檔案失敗的原因。
#[derive(Debug, Error)]
pub enum WatchError {
    /// 無法開始監看資料夾。
    #[error("無法監看 {}：{source}", path.display())]
    Watch {
        /// 資料夾路徑。
        path: PathBuf,
        /// 底層的錯誤。
        source: notify::Error,
    },
    /// 讀取檔案失敗（例如其他程式正在寫入而鎖住檔案），之後可以再試。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 檔案的新內容不是有效的 UTF-8。
    #[error("{} 不是有效的 UTF-8 文字", path.display())]
    InvalidUtf8 {
        /// 檔案路徑。
        path: PathBuf,
    },
}

localized! {
    WatchError {
        Watch { path, source } => {
            en: "Couldn't watch {path} for changes: {source}",
            ja: "{path} の変更を監視できません：{source}",
        },
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        InvalidUtf8 { path } => {
            en: "{path} isn't valid UTF-8 text",
            ja: "{path} は有効な UTF-8 テキストではありません",
        },
    }
}

/// 檔案變動後，依原檔目前的內容決定已開啟的文件該怎麼處理。
///
/// `base` 是目前編輯所依據的原檔雜湊，`unsaved` 是否有未存變更。內容和 `base` 相同時一律忽略，
/// 所以自己存檔觸發的通知不會造成重新載入。有未存變更時不解碼內容，直接回報衝突。
pub fn react(path: &Path, base: ContentHash, unsaved: bool) -> Result<Reaction, WatchError> {
    reach(path);
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Reaction::Missing),
        Err(source) => {
            return Err(WatchError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    if ContentHash::of(&bytes) == base {
        return Ok(Reaction::Ignore);
    }
    if unsaved {
        return Ok(Reaction::Conflict);
    }
    String::from_utf8(bytes)
        .map(Reaction::Reload)
        .map_err(|_| WatchError::InvalidUtf8 {
            path: path.to_path_buf(),
        })
}
