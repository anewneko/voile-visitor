use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use super::hash::ContentHash;
use super::write::write_atomically;
use crate::disk::reach;
use crate::language::localized;

/// 存檔失敗的原因。`Conflict`、`Missing` 時沒有寫入任何東西，要讓使用者選擇後再用 [`save_anyway`]。
#[derive(Debug, Error)]
pub enum SaveError {
    /// 原檔在開始編輯後被外部修改。
    #[error("{} 在編輯期間被其他程式修改過", path.display())]
    Conflict {
        /// 檔案路徑。
        path: PathBuf,
        /// 原檔目前的雜湊值。
        current: ContentHash,
    },
    /// 原檔已被刪除或移動。
    #[error("{} 已不存在", path.display())]
    Missing {
        /// 檔案路徑。
        path: PathBuf,
    },
    /// 讀取原檔失敗。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 寫入失敗；原檔維持原樣。
    #[error("無法寫入 {}：{source}", path.display())]
    Write {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
}

localized! {
    SaveError {
        Conflict { path } => {
            en: "{path} was modified by another app while you were editing it",
            ja: "{path} は編集中に別のアプリで変更されました",
        },
        Missing { path } => { en: "{path} no longer exists", ja: "{path} は存在しなくなりました" },
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        Write { path, source } => {
            en: "Couldn't write to {path}: {source}",
            ja: "{path} に書き込めませんでした：{source}",
        },
    }
}

/// 原檔目前內容的雜湊值；檔案不存在時為 `None`。
pub fn current_hash(path: &Path) -> io::Result<Option<ContentHash>> {
    reach(path);
    match fs::read(path) {
        Ok(bytes) => Ok(Some(ContentHash::of(bytes))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// 存檔：原檔的雜湊值仍是 `base`（開始編輯時的狀態）才寫入，回傳新內容的雜湊值。
///
/// 原檔已被改成和 `text` 完全相同時視為成功，不再寫入。
pub fn save(path: &Path, text: &str, base: ContentHash) -> Result<ContentHash, SaveError> {
    let current = current_hash(path).map_err(|source| SaveError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let saved = ContentHash::of(text);
    match current {
        Some(current) if current == saved => Ok(saved),
        Some(current) if current == base => save_anyway(path, text),
        Some(current) => Err(SaveError::Conflict {
            path: path.to_path_buf(),
            current,
        }),
        None => Err(SaveError::Missing {
            path: path.to_path_buf(),
        }),
    }
}

/// 不檢查原檔，直接寫入（使用者已選擇覆蓋或重新建立）。回傳新內容的雜湊值。
pub fn save_anyway(path: &Path, text: &str) -> Result<ContentHash, SaveError> {
    write_atomically(path, text.as_bytes()).map_err(|source| SaveError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(ContentHash::of(text))
}
