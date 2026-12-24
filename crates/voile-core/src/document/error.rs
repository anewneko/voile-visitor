use std::io;
use std::path::PathBuf;

use super::block::BlockId;
use crate::language::Localized;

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

impl Localized for DocumentError {}
