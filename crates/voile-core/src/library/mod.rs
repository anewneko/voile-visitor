//! 書庫與索引：登錄根目錄、掃描其中所有 Markdown，建立 SQLite 索引並隨檔案變動更新。
//!
//! 可以登錄多個書庫，全部同時有效；根目錄不可互相包含，所以每份文件最多屬於一個書庫。
//! 索引放在應用程式設定目錄，不放進書庫資料夾。索引只是快取：標籤等中繼資料寫在文件的
//! frontmatter，索引損毀時刪掉重新掃描即可。掃描只讀取檔案，不搬動、不改寫。

mod access;
mod fulltext;
mod index;
mod links;
mod metadata;
mod moves;
mod open;
mod outline;
mod paths;
mod query;
mod registry;
mod scan;
mod tree;

#[cfg(test)]
mod tests;

use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::language::localized;

pub use access::Access;
pub(crate) use fulltext::{Candidate, Filter, FulltextReader, Shard};
pub(crate) use links::{HeadingRecord, LinkRecord, SourceLink};
pub use metadata::{Metadata, tag_key, tag_matches};
pub(crate) use metadata::{clean_tag, list_item_tag, same_tag};
pub use moves::{MoveRecord, find_move, moves_after};
pub use open::Library;
pub use outline::{OutlineDocument, OutlineHeading, OutlineMatch, filter_outline, outline};
pub(crate) use paths::{is_ignored, join, path_key, relative_key, relative_to};
pub use paths::{is_indexed_name, is_skipped_dir};
pub use query::IndexedDocument;
pub(crate) use registry::library_within;
pub use registry::{LibraryEntry, LibraryId, Overlap, Registry, Scope};
pub use tree::{Folder, TreeDocument, document_tree, vanished_folders};

/// 掃描進度：需要讀取的檔案中已處理幾個。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// 已處理的檔案數。
    pub done: usize,
    /// 需要讀取的檔案總數（大小與修改時間都沒變的檔案不讀，不算在內）。
    pub total: usize,
}

/// 一次掃描或更新對索引造成的變動。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanReport {
    /// 新加入索引的文件數。
    pub added: usize,
    /// 重新讀取的文件數。
    pub updated: usize,
    /// 從索引移除的文件數。
    pub removed: usize,
}

impl ScanReport {
    /// 是否沒有任何變動。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn merge(&mut self, other: Self) {
        self.added += other.added;
        self.updated += other.updated;
        self.removed += other.removed;
    }
}

/// 書庫操作的錯誤。
#[derive(Debug, Error)]
pub enum LibraryError {
    /// 找不到應用程式設定目錄。
    #[error("找不到應用程式設定目錄")]
    NoConfigDir,
    /// 讀寫檔案失敗。
    #[error("無法存取 {}：{source}", path.display())]
    Io {
        /// 檔案或資料夾路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 登錄清單內容損毀。
    #[error("書庫清單 {} 已損毀：{source}", path.display())]
    CorruptRegistry {
        /// 清單檔路徑。
        path: PathBuf,
        /// 解析錯誤。
        source: serde_json::Error,
    },
    /// 登錄清單由較新版本的程式寫入，無法讀取。
    #[error("書庫清單 {} 的格式版本 {version} 無法讀取", path.display())]
    UnknownVersion {
        /// 清單檔路徑。
        path: PathBuf,
        /// 檔案中的版本號。
        version: u32,
    },
    /// 要登錄的路徑不是存在的資料夾。
    #[error("{} 不是可用的資料夾：{source}", path.display())]
    NotADirectory {
        /// 要登錄的路徑。
        path: PathBuf,
        /// 原因。
        source: io::Error,
    },
    /// 要登錄的根目錄和既有書庫重疊。
    #[error(
        "{} 和已新增的書庫「{}」（{}）重疊：{overlap}",
        root.display(),
        existing.name(),
        existing.root().display()
    )]
    Overlap {
        /// 要登錄的根目錄（整理過）。
        root: PathBuf,
        /// 重疊的既有書庫。
        existing: LibraryEntry,
        /// 重疊的方式。
        overlap: Overlap,
    },
    /// 根目錄目前無法存取（例如外接硬碟拔掉、網路磁碟斷線）。索引保持原樣。
    #[error("無法存取書庫 {}：{source}", root.display())]
    Unavailable {
        /// 根目錄。
        root: PathBuf,
        /// 原因。
        source: io::Error,
    },
    /// 索引還沒有建立（第一次掃描尚未完成），或是由其他版本的程式建立。
    #[error("書庫索引 {} 尚未建立完成", path.display())]
    NotReady {
        /// 索引檔路徑。
        path: PathBuf,
    },
    /// 索引資料庫的錯誤。
    #[error("書庫索引 {} 發生錯誤：{source}", path.display())]
    Index {
        /// 索引檔路徑。
        path: PathBuf,
        /// SQLite 的錯誤。
        source: rusqlite::Error,
    },
}

localized! {
    LibraryError {
        NoConfigDir => {
            en: "The app's settings folder wasn't found",
            ja: "アプリの設定フォルダーが見つかりません",
        },
        Io { path, source } => {
            en: "Couldn't access {path}: {source}",
            ja: "{path} にアクセスできませんでした：{source}",
        },
        CorruptRegistry { path, source } => {
            en: "The library list {path} is corrupted: {source}",
            ja: "ライブラリの一覧 {path} が破損しています：{source}",
        },
        UnknownVersion { path, version } => {
            en: "The library list {path} uses format version {version}, which can't be read",
            ja: "ライブラリの一覧 {path} の形式バージョン {version} は読み取れません",
        },
        NotADirectory { path, source } => {
            en: "{path} isn't a usable folder: {source}",
            ja: "{path} は使用できるフォルダーではありません：{source}",
        },
        Overlap { root, existing, overlap } => {
            en: "{root} overlaps with the library \"{name}\" ({folder}): {overlap}"
                with (name = existing.name(), folder = existing.root().display()),
            ja: "{root} は追加済みのライブラリ「{name}」（{folder}）と重なっています：{overlap}"
                with (name = existing.name(), folder = existing.root().display()),
        },
        Unavailable { root, source } => {
            en: "Couldn't access the library {root}: {source}",
            ja: "ライブラリ {root} にアクセスできませんでした：{source}",
        },
        NotReady { path } => {
            en: "The library index {path} isn't complete yet",
            ja: "ライブラリのインデックス {path} はまだ作成が完了していません",
        },
        Index { path, source } => {
            en: "There was an error in the library index {path}: {source}",
            ja: "ライブラリのインデックス {path} でエラーが発生しました：{source}",
        },
    }
}
