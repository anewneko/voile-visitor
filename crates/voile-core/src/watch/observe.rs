use std::fs;
use std::io;
use std::path::Path;

use super::react::{Reaction, WatchError};
use crate::disk::reach;
use crate::draft::ContentHash;

/// 讀到的檔案現況（見 [`observe`]）。和 [`Observation::react`] 分開，讀取才能放在背景，
/// 等讀完再依文件當下的狀態判斷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observation {
    /// 檔案已被刪除、移動或改名。
    Missing,
    /// 檔案的內容。
    Found {
        /// 內容的雜湊值。
        hash: ContentHash,
        /// 內容；不是有效的 UTF-8 時為 `None`。
        text: Option<String>,
    },
}

/// 讀取檔案目前的內容。檔案不存在不算錯誤。
pub fn observe(path: &Path) -> Result<Observation, WatchError> {
    reach(path);
    match fs::read(path) {
        Ok(bytes) => Ok(Observation::Found {
            hash: ContentHash::of(&bytes),
            text: String::from_utf8(bytes).ok(),
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Observation::Missing),
        Err(source) => Err(WatchError::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

impl Observation {
    /// 剛寫入的內容 `text`（雜湊值是 `hash`）。
    pub fn saved(text: &str, hash: ContentHash) -> Self {
        Self::Found {
            hash,
            text: Some(text.to_owned()),
        }
    }

    /// 已開啟的文件該怎麼處理。規則見 [`super::react`]。
    pub fn react(
        &self,
        path: &Path,
        base: ContentHash,
        unsaved: bool,
    ) -> Result<Reaction, WatchError> {
        match self {
            Self::Missing => Ok(Reaction::Missing),
            Self::Found { hash, .. } if *hash == base => Ok(Reaction::Ignore),
            Self::Found { .. } if unsaved => Ok(Reaction::Conflict),
            Self::Found { text, .. } => {
                text.clone()
                    .map(Reaction::Reload)
                    .ok_or_else(|| WatchError::InvalidUtf8 {
                        path: path.to_path_buf(),
                    })
            }
        }
    }
}
