use std::path::PathBuf;

use super::{BatchReport, SkipReason};
use crate::tags::{TagError, add_to_file, clean_all, remove_from_file, set_archived_in_file};

/// 對多份文件做的標籤或歸檔操作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagChange {
    /// 加上這些標籤（已有的略過）。
    Add(Vec<String>),
    /// 移除這些標籤（沒有的略過）。
    Remove(Vec<String>),
    /// 歸檔。
    Archive,
    /// 取消歸檔。
    Unarchive,
}

/// 對每份文件套用 `change`，有變動的寫回檔案（規則同 [`add_to_file`]、[`set_archived_in_file`]）。
///
/// 標籤本身不能用（空的、含換行）時整批不做，回傳錯誤；個別文件的問題記為跳過，不影響其他文件。
pub fn apply_tags(paths: &[PathBuf], change: &TagChange) -> Result<BatchReport, TagError> {
    if let TagChange::Add(tags) | TagChange::Remove(tags) = change {
        clean_all(tags)?;
    }
    let mut report = BatchReport::default();
    for path in paths {
        let changed = match change {
            TagChange::Add(tags) => add_to_file(path, tags).map(|done| !done.changed.is_empty()),
            TagChange::Remove(tags) => {
                remove_from_file(path, tags).map(|done| !done.changed.is_empty())
            }
            TagChange::Archive => set_archived_in_file(path, true),
            TagChange::Unarchive => set_archived_in_file(path, false),
        };
        match changed {
            Ok(true) => report.changed.push(path.clone()),
            Ok(false) => report.unchanged.push(path.clone()),
            Err(error) => report.skip(path.clone(), SkipReason::from(error)),
        }
    }
    Ok(report)
}
