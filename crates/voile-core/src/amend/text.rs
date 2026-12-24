use std::borrow::Cow;

use super::AmendError;
use crate::document::{LineEnding, SourceRange};
use crate::privacy::{Masked, REDACTED};

const BOM: char = '\u{feff}';

/// 把 `source` 中的 `old` 換成 `new`，回傳修改後的全文。
///
/// `old` 必須在遮蔽防窺後的文字裡剛好出現一次，而且不能碰到防窺的內容。比對時不分換行格式，
/// 寫入時換行沿用原檔的主要格式；`old` 和 `new` 開頭、結尾相同的部分不動。
pub fn replace_text(source: &str, old: &str, new: &str) -> Result<String, AmendError> {
    let masked = Masked::new(source);
    let old = unix(old.trim_start_matches(BOM));
    let new = unix(new.trim_start_matches(BOM));
    if old.is_empty() {
        return Err(AmendError::NoOldText);
    }
    if old.contains(REDACTED) {
        return Err(AmendError::CoversPrivate);
    }
    if old == new {
        return Err(AmendError::Unchanged);
    }
    let view = View::new(masked.text());
    let at = view.find_once(&old)?;
    let whole = view.original(at..at + old.len());
    if masked.covers_private(whole) {
        return Err(AmendError::CoversPrivate);
    }
    let (prefix, suffix) = shared_ends(&old, &new);
    let range = view.original(at + prefix..at + old.len() - suffix);
    let added = &new[prefix..new.len() - suffix];
    let added = LineEnding::detect(source).normalize(added);
    Ok(masked.replace(range, &added)?)
}

pub(super) fn unix(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

fn shared_ends(old: &str, new: &str) -> (usize, usize) {
    let shared = |pairs: &mut dyn Iterator<Item = (char, char)>| -> usize {
        pairs
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum()
    };
    let prefix = shared(&mut old.chars().zip(new.chars()));
    let rest = (&old[prefix..], &new[prefix..]);
    let suffix = shared(&mut rest.0.chars().rev().zip(rest.1.chars().rev()));
    (prefix, suffix)
}

struct View {
    text: String,
    removed: Vec<usize>,
}

impl View {
    fn new(original: &str) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut removed = Vec::new();
        for (index, piece) in original.split("\r\n").enumerate() {
            if index > 0 {
                removed.push(text.len());
                text.push('\n');
            }
            text.push_str(piece);
        }
        Self { text, removed }
    }

    fn find_once(&self, wanted: &str) -> Result<usize, AmendError> {
        let step = wanted.chars().next().map_or(1, char::len_utf8);
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(at) = self.text[from..].find(wanted).map(|at| from + at) {
            found.push(at);
            from = at + step;
        }
        match found.as_slice() {
            [] => Err(AmendError::NotFound),
            [at] => Ok(*at),
            _ => Err(AmendError::Ambiguous(found.len())),
        }
    }

    fn original(&self, range: std::ops::Range<usize>) -> SourceRange {
        let offset = |at: usize| at + self.removed.partition_point(|newline| *newline < at);
        SourceRange::new(offset(range.start), offset(range.end))
    }
}
