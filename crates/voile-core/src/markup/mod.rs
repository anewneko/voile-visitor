//! 行內標記的編輯：把選取的範圍包上成對的標記（粗體、斜體、防窺），或拿掉已有的標記。
//!
//! 只改標記本身，其他原文逐位元組不變。選取跨行時每一行各包一段（只包該行的內文，
//! 不含清單、引言等行首符號）；端點落在行內程式碼裡時往外擴到整段程式碼。
//! 包完會重新解析確認結果成立，不成立時（例如會和連結交錯）回傳 `None`。

mod elements;
mod marker;
mod pieces;

#[cfg(test)]
mod tests;

use crate::document::SourceRange;

pub use marker::{Marker, Toggled, toggle_marker};

pub(crate) use elements::{Elements, Kind, crosses, inside};
pub(crate) use pieces::line_pieces;

/// 一處文字替換：把 `range` 換成 `text`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    /// 要替換的原文範圍（插入時是空範圍）。
    pub range: SourceRange,
    /// 換上的文字。
    pub text: String,
}

/// 依序套用互不重疊的替換，回傳新的全文。超出範圍、不在字元邊界或和前一處重疊的替換略過。
pub fn apply_edits(text: &str, edits: &[TextEdit]) -> String {
    let mut sorted: Vec<&TextEdit> = edits.iter().collect();
    sorted.sort_by_key(|edit| (edit.range.start, edit.range.end));
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for edit in sorted {
        let SourceRange { start, end } = edit.range;
        let valid = at <= start
            && end <= text.len()
            && text.is_char_boundary(start)
            && text.is_char_boundary(end);
        if !valid {
            continue;
        }
        out.push_str(&text[at..start]);
        out.push_str(&edit.text);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// 行內樣式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// 粗體 `**…**`。
    Strong,
    /// 斜體 `*…*`。
    Emphasis,
}

impl Style {
    /// 包上這個樣式時用的標記。
    pub fn marker(self) -> &'static str {
        match self {
            Style::Strong => "**",
            Style::Emphasis => "*",
        }
    }

    fn kind(self) -> Kind {
        match self {
            Style::Strong => Kind::Strong,
            Style::Emphasis => Kind::Emphasis,
        }
    }
}

/// `ranges` 的內文是否全部已經是 `style`。沒有內文時是 `false`。
pub fn has_style(text: &str, ranges: &[SourceRange], style: Style) -> bool {
    let elements = Elements::parse(text);
    let pieces = line_pieces(text, ranges, &elements);
    !pieces.is_empty()
        && pieces
            .iter()
            .all(|piece| innermost(&elements, style, *piece).is_some())
}

/// 切換 `ranges` 的樣式：全部已經是 `style` 時拿掉包住它們的標記，否則包上（裡面原有的
/// 同樣式標記一併拿掉）。做不到時回傳 `None`。
pub fn toggle_style(text: &str, ranges: &[SourceRange], style: Style) -> Option<Vec<TextEdit>> {
    let elements = Elements::parse(text);
    let pieces = line_pieces(text, ranges, &elements);
    if pieces.is_empty() {
        return None;
    }
    let found: Option<Vec<SourceRange>> = pieces
        .iter()
        .map(|piece| innermost(&elements, style, *piece))
        .collect();
    if let Some(mut styled) = found {
        styled.sort_by_key(|range| range.start);
        styled.dedup();
        let width = style.marker().len();
        return Some(
            styled
                .into_iter()
                .map(|range| strip(text, range, width))
                .collect(),
        );
    }
    if pieces.iter().any(|piece| {
        elements
            .inline
            .iter()
            .any(|(_, element)| crosses(*piece, *element))
            || elements
                .private
                .iter()
                .any(|span| crosses(*piece, span.outer()))
    }) {
        return None;
    }
    let marker = style.marker();
    let edits: Vec<TextEdit> = pieces
        .iter()
        .map(|piece| {
            let inner: Vec<SourceRange> = elements
                .styled(style.kind())
                .filter(|element| inside(*element, *piece))
                .collect();
            wrap(text, *piece, &inner, marker.len(), (marker, marker))
        })
        .collect();
    verify(text, &edits, |after| {
        Elements::parse(after).styled(style.kind()).collect()
    })
    .then_some(edits)
}

fn innermost(elements: &Elements, style: Style, piece: SourceRange) -> Option<SourceRange> {
    elements
        .styled(style.kind())
        .filter(|element| inside(piece, *element))
        .min_by_key(|element| element.len())
}

pub(crate) fn strip(text: &str, outer: SourceRange, width: usize) -> TextEdit {
    TextEdit {
        range: outer,
        text: text[outer.start + width..outer.end - width].to_owned(),
    }
}

pub(crate) fn wrap(
    text: &str,
    piece: SourceRange,
    inner: &[SourceRange],
    width: usize,
    (open, close): (&str, &str),
) -> TextEdit {
    let mut body = String::from(open);
    let mut at = piece.start;
    let mut sorted = inner.to_vec();
    sorted.sort_by_key(|range| range.start);
    for range in &sorted {
        if range.start < at {
            continue;
        }
        body.push_str(&text[at..range.start]);
        body.push_str(&text[range.start + width..range.end - width]);
        at = range.end;
    }
    body.push_str(&text[at..piece.end]);
    body.push_str(close);
    TextEdit {
        range: piece,
        text: body,
    }
}

pub(crate) fn verify(
    text: &str,
    edits: &[TextEdit],
    found: impl FnOnce(&str) -> Vec<SourceRange>,
) -> bool {
    let after = apply_edits(text, edits);
    let found = found(&after);
    let mut sorted: Vec<&TextEdit> = edits.iter().collect();
    sorted.sort_by_key(|edit| edit.range.start);
    let mut delta: isize = 0;
    sorted.into_iter().all(|edit| {
        let start = edit.range.start.checked_add_signed(delta);
        delta += isize::try_from(edit.text.len()).unwrap_or(isize::MAX)
            - isize::try_from(edit.range.len()).unwrap_or(isize::MAX);
        start.is_some_and(|start| found.contains(&SourceRange::new(start, start + edit.text.len())))
    })
}
