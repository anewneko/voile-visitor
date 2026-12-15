//! 連結與導覽：解析 Markdown 連結目標、產生標題錨點、記錄分頁的瀏覽歷史。
//!
//! 連結字串一律原樣傳進來（渲染層不做任何解碼）。路徑的 `%` 編碼與未編碼寫法都接受，
//! 也接受 `<...>` 包住的寫法；錨點採 GitHub 規則。

mod anchor;
mod decode;
mod history;
mod path;
mod target;

#[cfg(test)]
mod tests;

pub use anchor::{Anchor, AnchorGenerator, anchors, find_anchor, slug};
pub(crate) use decode::{decode_or_keep, percent_decode};
pub use history::{History, HistoryEntry, HistoryError, ScrollPosition};
pub use path::{MARKDOWN_EXTENSIONS, is_markdown_path, normalize};
pub use target::LinkTarget;
