//! 批次操作：一次對多份文件增減標籤、歸檔／取消歸檔、取代文字。
//!
//! 每份文件各自套用單份的規則（標籤與歸檔見 [`crate::tags`]），寫入方式同存檔（寫暫存檔再改名，
//! 寫入前比對內容雜湊）。某一份失敗不影響其他份，結果收集成 [`BatchReport`]：成功、沒有變動、
//! 跳過（附原因）。有未存變更或草稿的文件由呼叫端判斷，以 [`SkipReason::Unsaved`] 記入報告。

mod replace;
mod retag;

#[cfg(test)]
mod tests;

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::draft::SaveError;
use crate::language::{Reason, localized};
use crate::tags::TagError;

pub use replace::{
    Excerpt, Preview, ReplaceError, ReplacePreview, apply_replace, find_matches, preview_replace,
    replace_text,
};
pub use retag::{TagChange, apply_tags};

/// 批次操作的結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchReport {
    /// 有改寫並寫回的文件。
    pub changed: Vec<PathBuf>,
    /// 不需要改寫的文件（例如要加的標籤本來就有）。
    pub unchanged: Vec<PathBuf>,
    /// 沒有處理的文件與原因。
    pub skipped: Vec<Skipped>,
    /// 取代文字時，所有寫回的文件合計取代了幾處；標籤與歸檔為 0。
    pub occurrences: usize,
}

impl BatchReport {
    /// 加入一份跳過的文件。
    pub fn skip(&mut self, path: PathBuf, reason: SkipReason) {
        self.skipped.push(Skipped { path, reason });
    }
}

/// 跳過的一份文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// 文件路徑。
    pub path: PathBuf,
    /// 原因。
    pub reason: SkipReason,
}

/// 文件被跳過的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// 已開分頁有未存的變更，或有未存的草稿（呼叫端判斷）。
    Unsaved,
    /// 檔案在讀取（或預覽）之後被其他程式修改。
    Changed,
    /// 檔案已不存在。
    Missing,
    /// 讀寫失敗，或 frontmatter 無法修改；附說明。
    Failed(Reason),
}

impl fmt::Display for SkipReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsaved => formatter.write_str("有未存的變更或草稿，請先儲存或捨棄"),
            Self::Changed => formatter.write_str("檔案在這之前被其他程式修改過"),
            Self::Missing => formatter.write_str("檔案已不存在"),
            Self::Failed(reason) => reason.fmt(formatter),
        }
    }
}

localized! {
    SkipReason {
        Unsaved => {
            en: "It has unsaved changes or a draft, so save or discard them first",
            ja: "未保存の変更か下書きがあるため、先に保存するか破棄してください",
        },
        Changed => {
            en: "The file was modified by another app in the meantime",
            ja: "その間に別のアプリでファイルが変更されました",
        },
        Missing => { en: "The file no longer exists", ja: "ファイルが存在しなくなりました" },
        Failed(reason) => { en: "{reason}", ja: "{reason}" },
    }
}

impl From<TagError> for SkipReason {
    fn from(error: TagError) -> Self {
        match error {
            TagError::Save(error) => error.into(),
            TagError::Read { source, .. } if source.kind() == io::ErrorKind::NotFound => {
                Self::Missing
            }
            error => Self::Failed(Reason::new(error)),
        }
    }
}

impl From<SaveError> for SkipReason {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::Conflict { .. } => Self::Changed,
            SaveError::Missing { .. } => Self::Missing,
            error => Self::Failed(Reason::new(error)),
        }
    }
}
