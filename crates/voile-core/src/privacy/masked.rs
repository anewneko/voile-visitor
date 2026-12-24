use thiserror::Error;

use super::redact::concealed;
use super::{REDACTED, guard};
use crate::document::SourceRange;

/// 修改會影響防窺的內容、數量或順序，或無法確定不會影響。沒有說明細節，以免洩漏防窺的內容。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("修改會影響防窺（>!…!<），或無法確定不會影響")]
pub struct PrivacyChanged;

/// 遮蔽後的文字，記得每一段對應到原文的哪裡。文字和 [`super::redact`] 的結果相同。
///
/// 用來讓 AI 依它讀得到的內容修改文件：修改寫成「遮蔽後的文字的一個範圍換成另一段文字」，
/// 由 [`Masked::replace`] 套用到原文。
#[derive(Debug, Clone)]
pub struct Masked<'a> {
    source: &'a str,
    text: String,
    pub(super) hidden: Vec<Hidden>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Hidden {
    pub(super) source: SourceRange,
    masked: SourceRange,
}

impl<'a> Masked<'a> {
    /// 遮蔽 `source` 的防窺。
    pub fn new(source: &'a str) -> Self {
        let mut text = String::with_capacity(source.len());
        let mut hidden = Vec::new();
        let mut at = 0;
        for range in concealed(source) {
            text.push_str(&source[at..range.start]);
            let start = text.len();
            text.push_str(REDACTED);
            hidden.push(Hidden {
                source: range,
                masked: SourceRange::new(start, text.len()),
            });
            at = range.end;
        }
        text.push_str(&source[at..]);
        Self {
            source,
            text,
            hidden,
        }
    }

    /// 遮蔽後的文字。
    pub fn text(&self) -> &str {
        &self.text
    }

    /// 遮蔽後的文字中的 `range` 是否包含 `>!（已遮蔽）!<` 裡的「（已遮蔽）」，或其中一部分。
    ///
    /// 只看遮蔽後的文字：文件本來就寫著這段文字時也算，才不會透露它是不是真的防窺。
    pub fn covers_private(&self, range: SourceRange) -> bool {
        guard::placeholders(&self.text)
            .into_iter()
            .any(|placeholder| range.overlaps(placeholder))
    }

    /// 把遮蔽後的文字中的 `range` 換成 `new`，回傳修改後的原文；範圍以外逐位元組不變。
    ///
    /// 修改前後防窺的內容、數量、順序必須完全相同，而且除了這次修改，遮蔽後的文字也要相同，
    /// 否則回傳 [`PrivacyChanged`]。能不能改先只看遮蔽後的文字決定，不受防窺的內容影響，
    /// 才不能用「有沒有被拒絕」反推內容；所以含有防窺的段落裡，可能和防窺的內容互相作用的修改一律拒絕。
    pub fn replace(&self, range: SourceRange, new: &str) -> Result<String, PrivacyChanged> {
        let valid =
            self.text.is_char_boundary(range.start) && self.text.is_char_boundary(range.end);
        if !valid || self.touches_private(range) {
            return Err(PrivacyChanged);
        }
        let expected = splice(&self.text, range, new);
        if !guard::is_safe(&self.text, &expected) {
            return Err(PrivacyChanged);
        }
        let start = self.source_offset(range.start);
        let end = self.source_offset(range.end);
        let changed = splice(self.source, SourceRange::new(start, end), new);
        let after = Masked::new(&changed);
        if after.text != expected || !after.contents().eq(self.contents()) {
            return Err(PrivacyChanged);
        }
        drop(after);
        Ok(changed)
    }

    fn touches_private(&self, range: SourceRange) -> bool {
        guard::placeholders(&self.text)
            .into_iter()
            .any(|placeholder| range.start <= placeholder.end && placeholder.start <= range.end)
    }

    pub(super) fn contents(&self) -> impl Iterator<Item = &str> {
        self.hidden
            .iter()
            .map(|hidden| &self.source[hidden.source.to_range()])
    }

    fn source_offset(&self, masked: usize) -> usize {
        let before = self
            .hidden
            .partition_point(|hidden| hidden.masked.end <= masked);
        match before.checked_sub(1).map(|index| self.hidden[index]) {
            Some(hidden) => hidden.source.end + (masked - hidden.masked.end),
            None => masked,
        }
    }
}

/// 從 `before` 改成 `after` 時，防窺的內容、數量、順序是否完全相同。以 [`super::redact`] 的範圍為準。
///
/// 只比對結果；修改的內容由 AI 決定時用 [`Masked::replace`]，它的拒絕不會洩漏防窺的內容。
pub fn keeps_private(before: &str, after: &str) -> bool {
    let [before, after] = [before, after].map(Masked::new);
    before.contents().eq(after.contents())
}

fn splice(text: &str, range: SourceRange, new: &str) -> String {
    let mut out = String::with_capacity(text.len() - range.len() + new.len());
    out.push_str(&text[..range.start]);
    out.push_str(new);
    out.push_str(&text[range.end..]);
    out
}
