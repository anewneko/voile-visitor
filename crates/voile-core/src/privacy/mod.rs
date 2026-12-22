//! 防窺標記：行內用 `>!…!<` 包住不讓 MCP 讀到的內容（例如帳號密碼）。
//!
//! 規則：
//! - 同一行內、未跳脫的 `>!` 和其後第一個未跳脫的 `!<` 成對，內容不能是空的或只有空白。
//!   防窺不能跨行；同一行可以有好幾段。`\>!`、`\!<` 是跳脫。
//! - 行首的 `>!`（含清單項目、引言之後）在同一行有成對的 `!<` 時是防窺，不是引言。
//! - 程式碼（行內與區塊）、HTML、連結網址、frontmatter 裡的不算：兩個標記都要落在同一個
//!   段落、標題或表格儲存格的一般文字裡。
//!
//! 判斷方式是把成對的標記換成兩個同樣佔 2 位元組的控制字元（[`OPEN_SENTINEL`]、
//! [`CLOSE_SENTINEL`]）再交給 pulldown-cmark 解析，所以位元組偏移不變；渲染時也用同樣的
//! 替換（[`mark_private`]），控制字元在解析結果裡是一般文字。

mod edit;
mod scan;

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use crate::document::SourceRange;

pub use edit::{is_private, toggle_private};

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
pub fn private_spans(text: &str) -> Vec<PrivateSpan> {
    scan::private_spans(text)
}

/// 把成立的防窺標記換成 [`OPEN_SENTINEL`]、[`CLOSE_SENTINEL`]，位元組長度不變。
/// 沒有防窺時不複製。
pub fn mark_private(text: &str) -> Cow<'_, str> {
    let spans = private_spans(text);
    if spans.is_empty() {
        return Cow::Borrowed(text);
    }
    Cow::Owned(scan::substitute(text, &spans))
}

/// 把 [`mark_private`] 換上的字元換回原本的標記。
pub fn restore_markers(text: &str) -> Cow<'_, str> {
    if !text.contains([OPEN_SENTINEL, CLOSE_SENTINEL]) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.replace(OPEN_SENTINEL, OPEN)
            .replace(CLOSE_SENTINEL, CLOSE),
    )
}

/// 把每段防窺的內容換成 [`REDACTED`]，保留標記，其他部分逐位元組不變。沒有防窺時不複製。
pub fn redact(text: &str) -> Cow<'_, str> {
    let spans = private_spans(text);
    if spans.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for span in spans {
        let content = span.content();
        out.push_str(&text[at..content.start]);
        out.push_str(REDACTED);
        at = content.end;
    }
    out.push_str(&text[at..]);
    Cow::Owned(out)
}
