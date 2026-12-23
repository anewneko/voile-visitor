use super::{Elements, Style, TextEdit, apply_edits, has_style, inside, strip, toggle_style};
use crate::document::SourceRange;
use crate::privacy::{self, is_private, toggle_private};

/// 可以切換的成對標記。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// 粗體或斜體。
    Style(Style),
    /// 防窺 `>!…!<`。
    Private,
}

impl Marker {
    /// 開頭與結尾標記。
    pub fn pair(self) -> (&'static str, &'static str) {
        match self {
            Marker::Style(style) => (style.marker(), style.marker()),
            Marker::Private => (privacy::OPEN, privacy::CLOSE),
        }
    }

    fn outers(self, elements: &Elements) -> Vec<SourceRange> {
        match self {
            Marker::Style(style) => elements.styled(style.kind()).collect(),
            Marker::Private => elements.private.iter().map(|span| span.outer()).collect(),
        }
    }

    fn covers(self, text: &str, range: SourceRange) -> bool {
        match self {
            Marker::Style(style) => has_style(text, &[range], style),
            Marker::Private => is_private(text, &[range]),
        }
    }

    fn toggle(self, text: &str, range: SourceRange) -> Option<Vec<TextEdit>> {
        match self {
            Marker::Style(style) => toggle_style(text, &[range], style),
            Marker::Private => toggle_private(text, &[range]),
        }
    }
}

/// [`toggle_marker`] 的結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toggled {
    /// 要套用的替換（多處修改合成一處）。
    pub edit: TextEdit,
    /// 套用後的選取；空範圍是游標位置。
    pub selection: SourceRange,
}

/// 在編輯中切換 `selection`（空範圍是游標）的標記。`word` 是游標所在的字，不在字上時是 `None`。
///
/// - 游標或整個選取在同種標記裡（含標記本身）：拿掉最外層的那一組。
/// - 沒有選取：包住 `word`。不在字上時，粗體、斜體插入一對空標記並把游標放在中間，
///   防窺不動作（空的防窺不成立）。
/// - 有選取：規則和 [`toggle_style`]、[`toggle_private`] 相同；只選到空白時當成沒有選取的字。
///
/// 做不到時回傳 `None`。
pub fn toggle_marker(
    text: &str,
    selection: SourceRange,
    word: Option<SourceRange>,
    marker: Marker,
) -> Option<Toggled> {
    let (open, close) = marker.pair();
    let selected = text.get(selection.to_range())?;
    let existing = marker
        .outers(&Elements::parse(text))
        .into_iter()
        .find(|outer| inside(selection, *outer));
    if let Some(outer) = existing {
        let (low, high) = (outer.start + open.len(), outer.end - close.len());
        let moved = |at: usize| at.clamp(low, high) - open.len();
        return Some(Toggled {
            edit: strip(text, outer, open.len()),
            selection: SourceRange::new(moved(selection.start), moved(selection.end)),
        });
    }
    if selected.trim().is_empty() {
        let word = word.filter(|_| selection.is_empty());
        return at_caret(text, selection.start, word, marker);
    }
    let removing = marker.covers(text, selection);
    let edits = marker.toggle(text, selection)?;
    let edit = combined(text, &edits)?;
    let (before, after) = if removing {
        (0, 0)
    } else {
        (open.len(), close.len())
    };
    let selection = SourceRange::new(
        edit.range.start + before,
        edit.range.start + edit.text.len() - after,
    );
    Some(Toggled { edit, selection })
}

fn at_caret(
    text: &str,
    caret: usize,
    word: Option<SourceRange>,
    marker: Marker,
) -> Option<Toggled> {
    let (open, close) = marker.pair();
    let edit = match marker {
        Marker::Private => combined(text, &toggle_private(text, &[word?])?)?,
        Marker::Style(_) => {
            let range = word.unwrap_or(SourceRange::new(caret, caret));
            TextEdit {
                range,
                text: format!("{open}{}{close}", text.get(range.to_range())?),
            }
        }
    };
    let caret = caret + open.len();
    Some(Toggled {
        edit,
        selection: SourceRange::new(caret, caret),
    })
}

fn combined(text: &str, edits: &[TextEdit]) -> Option<TextEdit> {
    let start = edits.iter().map(|edit| edit.range.start).min()?;
    let end = edits.iter().map(|edit| edit.range.end).max()?;
    let after = apply_edits(text, edits);
    let tail = text.len() - end;
    Some(TextEdit {
        range: SourceRange::new(start, end),
        text: after[start..after.len() - tail].to_owned(),
    })
}
