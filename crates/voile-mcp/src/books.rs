use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Serialize;
use voile_core::library::{IndexedDocument, LibraryEntry};
use voile_core::privacy;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct Book {
    #[schemars(description = "文件的絕對路徑")]
    pub(crate) path: PathBuf,
    #[schemars(description = "所屬書庫的名稱")]
    pub(crate) library: String,
    #[schemars(description = "相對於書庫根目錄的路徑，以 / 分隔")]
    pub(crate) relative: String,
    #[schemars(
        description = "frontmatter 的 title、第一個一級標題，或不含副檔名的檔名（防窺 >!…!< 的內容已遮蔽）"
    )]
    pub(crate) title: String,
    #[schemars(description = "frontmatter 的 tags")]
    pub(crate) tags: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[schemars(description = "已歸檔（frontmatter 的 archived: true）時為 true")]
    pub(crate) archived: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "無法解析時的原因，例如不是 UTF-8 文字")]
    pub(crate) problem: Option<String>,
}

impl Book {
    pub(crate) fn new(entry: &LibraryEntry, document: IndexedDocument) -> Self {
        Self {
            title: privacy::redact_plain(&document.display_title()).into_owned(),
            path: document.path,
            library: entry.name(),
            relative: document.relative,
            tags: document.tags,
            archived: document.archived,
            problem: document.problem,
        }
    }
}
