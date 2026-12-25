//! 連結關係：文件之間的連結、反向連結、斷鏈，以及移動或改名時更新連結。
//!
//! 只在同一個書庫內計算：連到其他書庫或書庫外的連結照常可以點開，但不列入反向連結與斷鏈。
//! 每份文件的連結與標題錨點在掃描時存進書庫索引（[`crate::library`]），查詢時不重讀檔案。
//! 連結的解讀和點開時相同（[`crate::link::LinkTarget::resolve_in`]）：`/` 開頭的連結指向書庫根目錄。
//!
//! 改寫連結只替換連結目標那一小段原文，其他內容逐位元組保持不變。

mod compose;
mod dest;
mod extract;
mod folder;
mod locate;
mod query;
mod relocate;
mod repair;
mod rewrite;

#[cfg(test)]
pub(crate) mod tests;

use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::document::{BlockKind, Document};
use crate::language::localized;
use crate::library::{HeadingRecord, LibraryError, LinkRecord, join, relative_to};
use crate::link::{anchors, slug};

pub(crate) use compose::link_text;
pub use compose::markdown_link;
pub(crate) use dest::{Written, resolve, same_path};
pub use extract::{Link, LinkKind, links};
pub(crate) use folder::documents_into;
pub use folder::{FolderPlan, plan_rename_folder, rename_folder};
pub use query::{Backlink, BrokenLink, BrokenReason, BrokenTarget, backlinks, broken_links, check};
pub use relocate::{MovePlan, MoveReport, PlannedEdit, execute, move_document, plan_move};
pub use repair::{
    Candidates, Created, Creation, DocumentCandidate, HeadingCandidate, RepairEdit, RepairError,
    RepairOptions, RepairPlan, RepairReport, Replacement, create_missing, plan_creation,
    plan_repair, repair, repair_options,
};
pub use rewrite::{Rewrite, rebase, retarget};

/// 連結關係操作的錯誤。
#[derive(Debug, Error)]
pub enum GraphError {
    /// 書庫或索引的錯誤。
    #[error(transparent)]
    Library(#[from] LibraryError),
    /// 文件不在任何書庫內。
    #[error("{} 不在任何書庫內", path.display())]
    NotInLibrary {
        /// 文件路徑。
        path: PathBuf,
    },
    /// 新位置和原本的文件不在同一個書庫內。
    #[error("{} 和原本的文件不在同一個書庫內", path.display())]
    OutsideLibrary {
        /// 新位置。
        path: PathBuf,
    },
    /// 新位置不會被書庫收錄。
    #[error(
        "{} 不會被書庫收錄：副檔名要是 .md 或 .markdown，而且不能在 . 開頭的資料夾或 node_modules 內",
        path.display()
    )]
    Unindexed {
        /// 新位置。
        path: PathBuf,
    },
    /// 新位置已經有檔案或資料夾。
    #[error("{} 已經存在", path.display())]
    Exists {
        /// 新位置。
        path: PathBuf,
    },
    /// 是書庫的根目錄，或裡面有另一個書庫的根目錄。
    #[error("資料夾裡有書庫「{name}」，請先移除那個書庫")]
    HoldsLibrary {
        /// 書庫的名稱。
        name: String,
    },
    /// 新位置和原本的位置相同。
    #[error("新位置和原本的位置相同")]
    SamePath,
    /// 讀取檔案失敗（含檔案不存在）。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 檔案內容不是 UTF-8 文字。
    #[error("{} 不是 UTF-8 文字", path.display())]
    NotUtf8 {
        /// 檔案路徑。
        path: PathBuf,
    },
    /// 移動或改名失敗；檔案都沒有變動。
    #[error("無法把 {} 移到 {}：{source}", from.display(), to.display())]
    Move {
        /// 原本的位置。
        from: PathBuf,
        /// 新位置。
        to: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
}

localized! {
    GraphError {
        Library(error) => { en: "{error}", ja: "{error}" },
        NotInLibrary { path } => {
            en: "{path} isn't in any library",
            ja: "{path} はどのライブラリにも含まれていません",
        },
        OutsideLibrary { path } => {
            en: "{path} isn't in the same library as the original document",
            ja: "{path} は元のドキュメントと同じライブラリにありません",
        },
        Unindexed { path } => {
            en: "Libraries skip {path}. The extension must be .md or .markdown, and the document \
                 can't be in node_modules or in a folder whose name starts with \".\".",
            ja: "{path} はライブラリの対象外です。拡張子は .md か .markdown にしてください。「.\
                 」で始まるフォルダーと node_modules の中には置けません。",
        },
        Exists { path } => { en: "{path} already exists", ja: "{path} はすでに存在します" },
        HoldsLibrary { name } => {
            en: "The folder contains the library \"{name}\". Remove that library first.",
            ja: "フォルダーの中にライブラリ「{name}」があります。先にそのライブラリの登録を解除\
                 してください。",
        },
        SamePath => {
            en: "The new location is the same as the current one",
            ja: "新しい場所が現在の場所と同じです",
        },
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        NotUtf8 { path } => {
            en: "{path} isn't UTF-8 text",
            ja: "{path} は UTF-8 のテキストではありません",
        },
        Move { from, to, source } => {
            en: "Couldn't move {from} to {to}: {source}",
            ja: "{from} を {to} に移動できませんでした：{source}",
        },
    }
}

pub(crate) fn index_entries(
    root: &Path,
    relative: &str,
    text: &str,
) -> (Vec<LinkRecord>, Vec<HeadingRecord>) {
    let document = Document::new(text);
    let path = join(root, relative);
    let names = headings(&document);
    let records = links(&document)
        .into_iter()
        .filter(|link| link.kind != LinkKind::Image)
        .filter_map(|link| {
            let resolved = dest::resolve(&link.dest, &path, Some(root))?;
            let target = relative_to(root, &resolved.path).filter(|target| !target.is_empty())?;
            Some(LinkRecord {
                target,
                anchor: resolved.anchor,
                start: link.span.start,
                dest: link.dest,
            })
        })
        .collect();
    (records, names)
}

fn headings(document: &Document) -> Vec<HeadingRecord> {
    anchors(document)
        .into_iter()
        .filter_map(|anchor| {
            let block = document.blocks().get(anchor.block)?;
            let BlockKind::Heading { level } = block.kind() else {
                return None;
            };
            Some(HeadingRecord {
                level,
                text: block.heading_text().unwrap_or_default().to_owned(),
                name: anchor.name,
            })
        })
        .collect()
}

fn has_anchor(names: &[String], fragment: &str) -> bool {
    names.iter().any(|name| name == fragment) || {
        let wanted = slug(fragment);
        names.contains(&wanted)
    }
}
