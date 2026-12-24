use std::fs;
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use super::AmendError;
use crate::draft::{ContentHash, replace_with};

static WRITING: Mutex<()> = Mutex::new(());

/// 檔案的一個版本：內容雜湊與修改時間。兩者都相同才算同一版。
///
/// 只比對內容還不夠：把原檔移走、在原處建立含有猜測內容的檔案，就能用「還是不是同一版」猜出防窺的內容。
/// 不能直接交給 AI，內容雜湊可以離線反推短密碼。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    hash: ContentHash,
    modified: Option<SystemTime>,
}

/// 讀取檔案的結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// 原文。
    pub text: String,
    /// 這一版。
    pub stamp: Stamp,
}

/// 讀取檔案的原文與版本。內容必須是 UTF-8，BOM 與換行原樣保留。
pub fn read(path: &Path) -> Result<Snapshot, AmendError> {
    let (bytes, stamp) = current(path).map_err(|source| AmendError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let text = String::from_utf8(bytes).map_err(|_| AmendError::NotUtf8 {
        path: path.to_path_buf(),
    })?;
    Ok(Snapshot { text, stamp })
}

/// 檔案仍是 `base` 這一版時換成 `text`，回傳新的版本；已經不是時回傳 [`AmendError::Changed`]，不寫入。
///
/// 寫暫存檔再改名，失敗時原檔維持原樣。暫存檔寫完、改名之前才比對版本，讓比對和取代之間的空檔最短。
pub fn write(path: &Path, text: &str, base: Stamp) -> Result<Stamp, AmendError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut changed = false;
    replace_with(path, |file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        changed = !matches!(current(path), Ok((_, now)) if now == base && now.modified.is_some());
        if changed {
            return Err(io::Error::other("檔案已被修改"));
        }
        Ok(())
    })
    .map_err(|source| {
        if changed {
            AmendError::Changed
        } else {
            AmendError::Write {
                path: path.to_path_buf(),
                source,
            }
        }
    })?;
    Ok(stamp_of(path, text))
}

pub(super) fn stamp_of(path: &Path, text: &str) -> Stamp {
    Stamp {
        hash: ContentHash::of(text),
        modified: modified(path),
    }
}

fn current(path: &Path) -> io::Result<(Vec<u8>, Stamp)> {
    let modified = modified(path);
    let bytes = fs::read(path)?;
    let hash = ContentHash::of(&bytes);
    Ok((bytes, Stamp { hash, modified }))
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}
