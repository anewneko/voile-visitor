//! 整理文件：在文件之間搬移段落、把一份文件依標題拆成多份、把多份合成一份。
//!
//! 三種操作都先算好計畫（[`Reorganization`]，不寫檔），經使用者確認後用 [`execute`] 執行。
//! 只動被搬的那段、插入點與連結目標，其他原文逐位元組不變；被搬的文字換行格式改成目標文件的，
//! BOM 不跟著搬。連到被改動文件的連結依錨點對照表（[`AnchorMap`]）改到新位置，連結寫法沿用
//! [`crate::graph`] 的規則。只限同一個書庫內。

mod assemble;
mod execute;
mod finish;
mod heading;
mod map;
mod merge;
mod movement;
mod names;
mod refs;
mod relink;
mod split;
mod wording;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use thiserror::Error;

use crate::draft::ContentHash;
use crate::graph::{GraphError, PlannedEdit};
use crate::language::{Reason, localized};
use crate::library::LibraryEntry;

pub use execute::{OrganizeReport, execute};
pub use heading::{default_split_level, enclosing_heading, heading_levels, section};
pub use map::{AnchorMap, Destination, DocumentMap, Lookup};
pub use merge::{MergeOptions, plan_merge};
pub use movement::{Insertion, Target, plan_move_blocks};
pub(crate) use names::FORBIDDEN;
pub use names::{file_name_for, unique_path};
pub use split::{SplitSection, default_split_paths, plan_split, split_sections};

/// 一次整理操作的種類與規模。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// 搬移 `blocks` 個區塊。
    Move {
        /// 搬移的區塊數。
        blocks: usize,
    },
    /// 拆成 `sections` 份新文件。
    Split {
        /// 拆出的新文件數。
        sections: usize,
    },
    /// 把 `documents` 份文件合成一份（含第一份）。
    Merge {
        /// 參與合併的文件數。
        documents: usize,
    },
}

/// 一份檔案在整理中的角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// 新建立的檔案。
    Created,
    /// 搬移的目標：移入的區塊數。
    Receives(usize),
    /// 搬移的來源：移出的區塊數。
    Gives(usize),
    /// 被拆分的原檔：拆出的節數（換成連到新檔的清單）。
    Lists(usize),
    /// 合併後的文件（順序中的第一份）：併入的文件數。
    Absorbs(usize),
    /// 被併入、內容換成一行轉址的原檔。
    Redirect,
    /// 被併入、會移到資源回收筒的原檔。
    Deleted,
}

impl Role {
    fn order(self) -> u8 {
        match self {
            Self::Created | Self::Receives(_) | Self::Absorbs(_) => 0,
            Self::Gives(_) | Self::Lists(_) => 1,
            Self::Redirect | Self::Deleted => 2,
        }
    }
}

/// 一份內容會變的檔案（建立、改寫或刪除）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// 檔案路徑（絕對路徑）。
    pub path: PathBuf,
    /// 計畫時檔案內容的雜湊值；新檔為 `None`（執行時必須還不存在）。
    pub base: Option<ContentHash>,
    /// 新的完整內容；刪除時為 `None`。
    pub text: Option<String>,
    /// 角色。
    pub role: Role,
    /// 這份檔案中改寫的連結數（不含移入、移出的內容本身）。
    pub links: usize,
}

/// 確認卡片要提醒的事。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// 被搬走的段落用到參考式連結定義（`[x][名稱]`）或腳註（`[^1]`），但定義留在原處。
    Dangling {
        /// 原本所在的文件。
        path: PathBuf,
        /// 名稱；腳註以 `^` 開頭。
        labels: Vec<String>,
    },
    /// 被併入文件的 frontmatter 中，會被捨棄的欄位（`tags` 會併入第一份）。
    DroppedFields {
        /// 被併入的文件。
        path: PathBuf,
        /// 欄位名稱。
        fields: Vec<String>,
    },
    /// 標籤無法併入第一份文件的 frontmatter。
    TagsNotMerged {
        /// 原因。
        reason: Reason,
    },
    /// 有六級標題，下移一層後仍是六級。
    LowestLevel {
        /// 文件。
        path: PathBuf,
    },
    /// 連到被改動文件、但找不到對應錨點的連結（原本就是斷鏈）：路徑照樣更新，錨點不動。
    UnknownAnchors {
        /// 連結所在的文件。
        path: PathBuf,
        /// 連結目標的原文。
        dests: Vec<String>,
    },
}

/// 搬移、拆分或合併前算好的所有修改。用 [`execute`] 執行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reorganization {
    /// 所屬的書庫。
    pub library: LibraryEntry,
    /// 操作的種類與規模。
    pub operation: Operation,
    /// 內容會變的檔案，依寫入順序（先寫新內容所在的地方，再改來源，最後移走原檔）。
    pub changes: Vec<FileChange>,
    /// 只改連結的其他文件，依路徑排序。
    pub others: Vec<PlannedEdit>,
    /// 索引說連到被改動的文件、但無法讀取或不是 UTF-8 的文件與原因；這些文件不會被修改。
    pub unreadable: Vec<(PathBuf, Reason)>,
    /// 錨點對照表：分頁歷史、書籤跟著換到新位置時使用。
    pub map: AnchorMap,
    /// 要提醒的事。
    pub warnings: Vec<Warning>,
}

impl Reorganization {
    /// 改寫的連結總數與牽涉的文件數。
    pub fn link_totals(&self) -> (usize, usize) {
        let mut documents = 0;
        let mut links = 0;
        for count in self
            .changes
            .iter()
            .map(|change| change.links)
            .chain(self.others.iter().map(|edit| edit.rewrite.count))
        {
            if count > 0 {
                documents += 1;
                links += count;
            }
        }
        (links, documents)
    }
}

/// 整理操作的錯誤。發生錯誤時沒有寫入任何檔案，除非是 [`OrganizeError::Interrupted`]。
#[derive(Debug, Error)]
pub enum OrganizeError {
    /// 書庫、路徑或讀檔的錯誤。
    #[error(transparent)]
    Graph(#[from] GraphError),
    /// 沒有可以搬移的區塊（frontmatter 不能搬）。
    #[error("沒有可以搬移的段落")]
    NothingToMove,
    /// 搬移的目標就是來源。
    #[error("目標就是來源文件；同一份文件內調整順序請直接編輯")]
    SameDocument,
    /// 選的位置在目標文件中不存在。
    #[error("目標文件中找不到選擇的標題，請重新選擇位置")]
    NoSuchHeading,
    /// 依這一層標題拆分時，前言之後沒有任何一節。
    #[error("文件中沒有 {level} 級標題，無法依這一層拆分")]
    NoSections {
        /// 標題層級。
        level: u8,
    },
    /// 新檔名的數目和拆出的節數不同，或新檔名重複。
    #[error("新檔名有重複或數目不符")]
    BadNames,
    /// 合併的文件少於兩份。
    #[error("至少要選兩份文件才能合併")]
    TooFew,
    /// 同一份文件選了兩次。
    #[error("{} 選了兩次", path.display())]
    Duplicate {
        /// 文件。
        path: PathBuf,
    },
    /// 執行時檔案內容和計畫時不同；什麼都沒有寫入，請重新操作。
    #[error("{} 在確認期間被修改過，沒有做任何變更，請重新操作", path.display())]
    Changed {
        /// 檔案。
        path: PathBuf,
    },
    /// 寫入途中失敗：已寫入的檔案留著，之後的步驟（含刪除原檔）都沒有做。
    #[error("寫入 {} 失敗：{reason}（已寫入 {} 份檔案，沒有刪除任何檔案）", path.display(), written.len())]
    Interrupted {
        /// 失敗的檔案。
        path: PathBuf,
        /// 原因。
        reason: Reason,
        /// 已寫入的檔案。
        written: Vec<PathBuf>,
    },
}

localized! {
    OrganizeError {
        Graph(error) => { en: "{error}", ja: "{error}" },
        NothingToMove => {
            en: "There are no blocks to move",
            ja: "移動できるブロックがありません",
        },
        SameDocument => {
            en: "The destination is the document itself. To reorder blocks within a document, \
                 edit it directly.",
            ja: "移動先が元のドキュメントと同じです。同じドキュメントの中で順序を変えるときは、\
                 直接編集してください。",
        },
        NoSuchHeading => {
            en: "The selected heading wasn't found in the destination document. Select a \
                 position again.",
            ja: "選択した見出しが移動先のドキュメントに見つかりません。位置を選び直してください。",
        },
        NoSections { level } => {
            en: "The document has no level {level} headings, so it can't be split at that level",
            ja: "ドキュメントにレベル {level} の見出しがないため、このレベルでは分割できません",
        },
        BadNames => {
            en: "Some new file names are the same, or the number of names doesn't match",
            ja: "新しいファイル名が重複しているか、数が合いません",
        },
        TooFew => {
            en: "Select at least two documents to merge",
            ja: "結合するには、ドキュメントを 2 件以上選択してください",
        },
        Duplicate { path } => {
            en: "{path} is selected twice",
            ja: "{path} が 2 回選択されています",
        },
        Changed { path } => {
            en: "{path} was modified while you were confirming, so nothing was changed. Try again.",
            ja: "確認している間に {path} が変更されたため、何も変更していません。もう一度操作し\
                 てください。",
        },
        Interrupted { path, reason, written } => {
            en: "Couldn't write to {path}: {reason} (files already written: {count}; no files \
                 were deleted)"
                with (count = written.len()),
            ja: "{path} に書き込めませんでした：{reason}（{count} 件のファイルは書き込み済みで、\
                 削除したファイルはありません）"
                with (count = written.len()),
        },
    }
}
