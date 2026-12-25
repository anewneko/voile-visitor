use std::io;
use std::path::PathBuf;

use super::block::BlockId;
use crate::language::localized;

/// 文件模型的錯誤。
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// 讀檔失敗。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 檔案內容不是有效的 UTF-8。
    #[error("{} 不是有效的 UTF-8 文字（第 {valid_up_to} 位元組之後）", path.display())]
    InvalidUtf8 {
        /// 檔案路徑。
        path: PathBuf,
        /// 有效 UTF-8 的位元組數。
        valid_up_to: usize,
    },
    /// 文件中沒有這個區塊（可能已因重新解析而消失）。
    #[error("文件中找不到區塊 {0:?}")]
    UnknownBlock(BlockId),
    /// 範圍超出文件長度、起點大於終點，或沒有落在字元邊界上。
    #[error("範圍 {start}..{end} 無效：超出文件長度或不在字元邊界上")]
    InvalidRange {
        /// 起點。
        start: usize,
        /// 終點。
        end: usize,
    },
}

localized! {
    DocumentError {
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        InvalidUtf8 { path, valid_up_to } => {
            en: "{path} isn't valid UTF-8 text (after byte {valid_up_to})",
            ja: "{path} は有効な UTF-8 テキストではありません（{valid_up_to} バイト目より後）",
        },
        UnknownBlock(block) => {
            en: "The block {block:?} wasn't found in the document",
            ja: "ドキュメントにブロック {block:?} が見つかりません",
        },
        InvalidRange { start, end } => {
            en: "The range {start}..{end} isn't valid: it goes past the end of the document or \
                 splits a character",
            ja: "範囲 {start}..{end} は無効です：ドキュメントの長さを超えているか、文字の境界に\
                 ありません",
        },
    }
}
