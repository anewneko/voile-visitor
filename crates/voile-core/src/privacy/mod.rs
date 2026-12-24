//! 防窺標記：行內用 `>!…!<` 包住不讓 MCP 讀到的內容（例如帳號密碼）。
//!
//! 規則：
//! - 同一行內、未跳脫的 `>!` 和其後第一個未跳脫的 `!<` 成對，內容不能是空的或只有空白。
//!   防窺不能跨行；同一行可以有好幾段。`\>!`、`\!<` 是跳脫。
//! - 標題（`#` 與底線式，含清單、引言裡的）不能使用防窺：裡面的 `>!…!<` 是一般文字，標記照原文
//!   顯示，MCP 也讀得到。行首的 `>!…!<` 下一行接 `===` 或 `---` 時仍是底線式標題，不會變成引言。
//! - 行首的 `>!`（含清單項目、引言之後）在同一行有成對的 `!<` 時是防窺，不是引言。
//! - 程式碼（行內與區塊）、HTML、連結網址、圖片說明、frontmatter 裡的不算：兩個標記都要落在同一個
//!   段落或表格儲存格的一般文字裡。這些地方的標記不參與配對，不會搶走後面真正防窺的
//!   另一個標記。給 MCP 的 [`redact`] 另外遮蔽程式碼與圖片說明裡同一行成對的標記。
//!
//! 寫了標記卻不算防窺、MCP 讀得到的地方由 [`exposed_spans`] 找出來，讓畫面提醒使用者。
//!
//! 判斷方式是把成對的標記換成兩個同樣佔 2 位元組的控制字元（[`OPEN_SENTINEL`]、
//! [`CLOSE_SENTINEL`]）再交給 pulldown-cmark 解析，所以位元組偏移不變；渲染時也用同樣的
//! 替換（[`mark_private`]），控制字元在解析結果裡是一般文字。標題裡成對的標記也要換，才不會影響
//! 結構（標題文字與錨點不變），但換成另外兩個字元（[`PLAIN_OPEN_SENTINEL`]、
//! [`PLAIN_CLOSE_SENTINEL`]），顯示前用 [`restore_plain`] 換回來。

mod edit;
mod exposed;
mod guard;
mod masked;
mod places;
mod redact;
mod scan;

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use crate::document::SourceRange;

pub use edit::{in_headings, is_private, toggle_private};
pub use exposed::{count_exposed, exposed_spans};
pub use masked::{Masked, PrivacyChanged, keeps_private};
pub use redact::redact;

/// 防窺的開頭標記。
pub const OPEN: &str = ">!";
/// 防窺的結尾標記。
pub const CLOSE: &str = "!<";
/// MCP 回傳時用來取代防窺內容的文字。
pub const REDACTED: &str = "（已遮蔽）";
/// [`mark_private`] 用來取代 [`OPEN`] 的字元（U+0091，UTF-8 也是 2 位元組）。
pub const OPEN_SENTINEL: char = '\u{91}';
/// [`mark_private`] 用來取代 [`CLOSE`] 的字元（U+0092，UTF-8 也是 2 位元組）。
pub const CLOSE_SENTINEL: char = '\u{92}';
/// [`mark_private`] 用來取代標題裡 [`OPEN`] 的字元（U+0081，UTF-8 也是 2 位元組），不是防窺。
pub const PLAIN_OPEN_SENTINEL: char = '\u{81}';
/// [`mark_private`] 用來取代標題裡 [`CLOSE`] 的字元（U+008D，UTF-8 也是 2 位元組），不是防窺。
pub const PLAIN_CLOSE_SENTINEL: char = '\u{8d}';

const SENTINELS: [char; 4] = [
    OPEN_SENTINEL,
    CLOSE_SENTINEL,
    PLAIN_OPEN_SENTINEL,
    PLAIN_CLOSE_SENTINEL,
];

/// 一段防窺：開頭、結尾標記的位元組偏移。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivateSpan {
    /// `>!` 的起點。
    pub open: usize,
    /// `!<` 的起點。
    pub close: usize,
}

impl PrivateSpan {
    /// 標記之間的內容。
    pub fn content(self) -> SourceRange {
        SourceRange::new(self.open + OPEN.len(), self.close)
    }

    /// 含兩個標記的整段。
    pub fn outer(self) -> SourceRange {
        SourceRange::new(self.open, self.close + CLOSE.len())
    }
}

/// `text` 中所有成立的防窺，依位置排序。`text` 可以是整份文件（含 frontmatter）或一個區塊。
/// 標題裡的不算。
pub fn private_spans(text: &str) -> Vec<PrivateSpan> {
    scan::pairs(text)
        .into_iter()
        .filter(|pair| !pair.in_heading)
        .map(|pair| pair.span)
        .collect()
}

/// 把成立的防窺標記換成 [`OPEN_SENTINEL`]、[`CLOSE_SENTINEL`]，標題裡成對的標記換成
/// [`PLAIN_OPEN_SENTINEL`]、[`PLAIN_CLOSE_SENTINEL`]，位元組長度不變。文字裡原本就有這些字元時換成別的控制字元，以免誤認。沒有要換的字元時不複製。
pub fn mark_private(text: &str) -> Cow<'_, str> {
    let pairs = scan::pairs(text);
    if pairs.is_empty() && !text.contains(SENTINELS) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(scan::substitute(text, &pairs))
}

/// 把 [`mark_private`] 換上的字元換回原本的標記。
pub fn restore_markers(text: &str) -> Cow<'_, str> {
    if !text.contains(SENTINELS) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        restore_plain(text)
            .replace(OPEN_SENTINEL, OPEN)
            .replace(CLOSE_SENTINEL, CLOSE),
    )
}

/// 只把標題裡的一般標記（[`PLAIN_OPEN_SENTINEL`]、[`PLAIN_CLOSE_SENTINEL`]）換回原文，
/// 防窺的字元不動。位元組長度不變。
pub fn restore_plain(text: &str) -> Cow<'_, str> {
    if !text.contains([PLAIN_OPEN_SENTINEL, PLAIN_CLOSE_SENTINEL]) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.replace(PLAIN_OPEN_SENTINEL, OPEN)
            .replace(PLAIN_CLOSE_SENTINEL, CLOSE),
    )
}
