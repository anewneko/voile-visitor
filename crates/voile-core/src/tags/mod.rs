//! 標籤的增減與歸檔：改寫文件 frontmatter 中的 `tags` 與 `archived`。
//!
//! 只替換 frontmatter 裡 `tags` 那幾行，其餘文字逐位元組保留（含 BOM、換行格式）。沒有 frontmatter
//! 時在文件開頭新增一段。沿用原本的寫法：行內清單（`[a, b]`）照樣寫成行內清單，區塊清單（`- a`）
//! 照樣一行一個、沿用原本的縮排；原本是字串（`tags: a, b`）或空值時改寫成行內清單。
//!
//! 標籤的比對規則和索引相同（見 [`crate::library::tag_key`]）：去掉前後空白與開頭的 `#` 之後，
//! 不分大小寫相同就是同一個標籤；檔案中保留原本的寫法。改寫後會再解析一次，確認標籤和預期相同才回傳。

mod archive;
mod edit;
mod empty;
mod entry;
mod file;
mod input;
mod list;
mod problem;
mod scalar;

#[cfg(test)]
mod tests;

use thiserror::Error;

use crate::draft::SaveError;
use crate::language::localized;
use crate::library::{Metadata, clean_tag, same_tag};

pub use archive::{set_archived, set_archived_in_file};
pub use file::{add_to_file, remove_from_file};
pub use input::split_tags;
pub use list::{Tag, TagList, list_tags};
pub use problem::{FieldProblem, TagProblem};

/// 一次增減標籤的結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retagged {
    /// 改寫後的全文；標籤沒有任何變動時為 `None`（不需要寫入）。
    pub text: Option<String>,
    /// 改寫後文件的所有標籤，依 frontmatter 中的順序。
    pub tags: Vec<String>,
    /// 實際加上或移除的標籤。
    pub changed: Vec<String>,
    /// 沒有變動的標籤：要加上的本來就有，或要移除的本來就沒有。
    pub unchanged: Vec<String>,
}

/// 無法增減標籤的原因。發生錯誤時不會寫入任何東西。
#[derive(Debug, Error)]
pub enum TagError {
    /// 沒有指定任何標籤。
    #[error("沒有指定標籤")]
    NoTags,
    /// 標籤本身不能用。
    #[error("標籤「{tag}」{reason}")]
    InvalidTag {
        /// 呼叫端給的標籤。
        tag: String,
        /// 原因。
        reason: TagProblem,
    },
    /// frontmatter 是 TOML（`+++`）。
    #[error("frontmatter 是 TOML（+++），目前只能修改 YAML（---）frontmatter 的標籤")]
    Toml,
    /// frontmatter 不是有效的 YAML。
    #[error("frontmatter 不是有效的 YAML，沒有修改：{reason}")]
    InvalidYaml {
        /// YAML 解析器的說明。
        reason: String,
    },
    /// frontmatter 的最上層不是「鍵: 值」的對照表。
    #[error("frontmatter 的最上層不是「鍵: 值」的形式，沒有修改")]
    NotAMapping,
    /// `tags` 的寫法無法只改那幾行而不影響其他內容。
    #[error("frontmatter 的 tags {reason}，無法自動修改，請直接編輯檔案")]
    Unsupported {
        /// 原因。
        reason: FieldProblem,
    },
    /// `archived` 的寫法無法只改那一行而不影響其他內容。
    #[error("frontmatter 的 archived {reason}，無法自動修改，請直接編輯檔案")]
    UnsupportedArchived {
        /// 原因。
        reason: FieldProblem,
    },
    /// 讀取檔案失敗。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: std::path::PathBuf,
        /// 底層的 I/O 錯誤。
        source: std::io::Error,
    },
    /// 檔案不是有效的 UTF-8 文字。
    #[error("{} 不是 UTF-8 文字", path.display())]
    NotUtf8 {
        /// 檔案路徑。
        path: std::path::PathBuf,
    },
    /// 寫入失敗，或檔案在讀取之後被其他程式修改（[`SaveError::Conflict`]）。
    #[error(transparent)]
    Save(#[from] SaveError),
}

localized! {
    TagError {
        NoTags => { en: "No tags were specified", ja: "タグが指定されていません" },
        InvalidTag { tag, reason } => {
            en: "The tag \"{tag}\" {reason}",
            ja: "タグ「{tag}」{reason}",
        },
        Toml => {
            en: "The front matter is TOML (+++), and only tags in YAML (---) front matter can be \
                 changed",
            ja: "フロントマターが TOML（+++）です（変更できるのは YAML（---）のフロントマターの\
                 タグだけです）",
        },
        InvalidYaml { reason } => {
            en: "The front matter isn't valid YAML, so it wasn't changed: {reason}",
            ja: "フロントマターが有効な YAML ではないため、変更していません：{reason}",
        },
        NotAMapping => {
            en: "The top level of the front matter isn't in the form \"key: value\", so it \
                 wasn't changed",
            ja: "フロントマターの最上位が「キー: 値」の形ではないため、変更していません",
        },
        Unsupported { reason } => {
            en: "The front matter field tags can't be changed automatically because {reason}, so \
                 edit the file directly",
            ja: "フロントマターの tags は{reason}ため、自動では変更できません（ファイルを直接編\
                 集してください）",
        },
        UnsupportedArchived { reason } => {
            en: "The front matter field archived can't be changed automatically because \
                 {reason}, so edit the file directly",
            ja: "フロントマターの archived は{reason}ため、自動では変更できません（ファイルを直\
                 接編集してください）",
        },
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        NotUtf8 { path } => {
            en: "{path} isn't UTF-8 text",
            ja: "{path} は UTF-8 のテキストではありません",
        },
        Save(error) => { en: "{error}", ja: "{error}" },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Add,
    Remove,
}

/// 在 Markdown 原文的 frontmatter 加上標籤（已有的略過），回傳改寫結果；不寫檔。
pub fn add(source: &str, tags: &[String]) -> Result<Retagged, TagError> {
    retag(source, tags, Change::Add)
}

/// 從 Markdown 原文的 frontmatter 移除標籤（沒有的略過），回傳改寫結果；不寫檔。
///
/// 移除後 frontmatter 只剩空的 `tags`（`tags: []`、`tags:`）與空白行時整段刪除，
/// 文件回到沒有 frontmatter 的樣子。
pub fn remove(source: &str, tags: &[String]) -> Result<Retagged, TagError> {
    retag(source, tags, Change::Remove)
}

pub(crate) fn retag(source: &str, tags: &[String], change: Change) -> Result<Retagged, TagError> {
    let wanted = clean_all(tags)?;
    let located = entry::locate(source)?;
    let before = Metadata::parse(source).tags;
    let present = |tag: &String| before.iter().any(|known| same_tag(known, tag));
    let (changed, unchanged): (Vec<String>, Vec<String>) = match change {
        Change::Add => wanted.into_iter().partition(|tag| !present(tag)),
        Change::Remove => {
            let (gone, missing): (Vec<String>, Vec<String>) =
                wanted.iter().cloned().partition(|tag| present(tag));
            let removed = before
                .iter()
                .filter(|known| gone.iter().any(|tag| same_tag(known, tag)))
                .cloned()
                .collect();
            (removed, missing)
        }
    };
    let after: Vec<String> = match change {
        Change::Add => before.iter().chain(&changed).cloned().collect(),
        Change::Remove => before
            .iter()
            .filter(|tag| !changed.contains(tag))
            .cloned()
            .collect(),
    };
    if changed.is_empty() {
        return Ok(Retagged {
            text: None,
            tags: before,
            changed,
            unchanged,
        });
    }
    let mut text = edit::apply(source, &located, &changed, &after, change)?;
    if change == Change::Remove {
        text = empty::drop_empty(text);
    }
    if Metadata::parse(&text).tags != after || entry::locate(&text).is_err() {
        return Err(TagError::Unsupported {
            reason: FieldProblem::Mismatch,
        });
    }
    Ok(Retagged {
        text: Some(text),
        tags: after,
        changed,
        unchanged,
    })
}

pub(crate) fn clean_all(tags: &[String]) -> Result<Vec<String>, TagError> {
    if tags.is_empty() {
        return Err(TagError::NoTags);
    }
    let mut result: Vec<String> = Vec::new();
    for raw in tags {
        let invalid = |reason| TagError::InvalidTag {
            tag: raw.clone(),
            reason,
        };
        let tag = clean_tag(raw).ok_or_else(|| invalid(TagProblem::Blank))?;
        if tag.chars().any(char::is_control) {
            return Err(invalid(TagProblem::Control));
        }
        if !result.iter().any(|known| same_tag(known, &tag)) {
            result.push(tag);
        }
    }
    Ok(result)
}
