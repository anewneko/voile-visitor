use std::fs;
use std::path::Path;

use crate::library::{is_indexed_name, is_skipped_dir};

/// 資料夾裡有什麼（含子資料夾；捷徑與連結點只算一個項目，不進去數）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Contents {
    /// 書庫收錄的 Markdown 文件數。
    pub documents: usize,
    /// 其他檔案數，包括書庫不收錄的（圖片、`.` 開頭的檔案與資料夾裡的檔案）。
    pub others: usize,
    /// 有資料夾讀不到，數字可能比實際少。
    pub incomplete: bool,
}

pub(super) fn contents_of(folder: &Path) -> Contents {
    let mut contents = Contents::default();
    count(folder, false, &mut contents);
    contents
}

fn count(folder: &Path, ignored: bool, contents: &mut Contents) {
    let Ok(entries) = fs::read_dir(folder) else {
        contents.incomplete = true;
        return;
    };
    for entry in entries {
        let Ok((entry, kind)) = entry.and_then(|entry| entry.file_type().map(|kind| (entry, kind)))
        else {
            contents.incomplete = true;
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let ignored = ignored || is_skipped_dir(&name);
        if kind.is_dir() {
            count(&entry.path(), ignored, contents);
        } else if !ignored && is_indexed_name(&name) {
            contents.documents += 1;
        } else {
            contents.others += 1;
        }
    }
}

#[cfg(windows)]
pub(super) fn size_of(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    fs::read_dir(path).map_or(0, |entries| {
        entries.flatten().map(|entry| size_of(&entry.path())).sum()
    })
}
