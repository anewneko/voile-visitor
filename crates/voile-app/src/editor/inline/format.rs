use std::ops::Range;

use crate::render::word_around;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wrap<'a> {
    pub open: &'a str,
    pub close: &'a str,
}

impl Wrap<'static> {
    pub(crate) const BOLD: Self = Self {
        open: "**",
        close: "**",
    };
    pub(crate) const ITALIC: Self = Self {
        open: "*",
        close: "*",
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Toggle {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    pub selection: Range<usize>,
}

pub(crate) fn toggle_wrap(
    source: &str,
    existing: &[Range<usize>],
    selection: Range<usize>,
    wrap: Wrap<'_>,
) -> Toggle {
    let (open, close) = (wrap.open.len(), wrap.close.len());
    let inside = existing.iter().find(|outer| {
        outer.len() >= open + close && outer.start <= selection.start && selection.end <= outer.end
    });
    if let Some(outer) = inside {
        let inner = outer.start + open..outer.end - close;
        let (low, high) = (inner.start, inner.end);
        let shifted = |at: usize| at.clamp(low, high) - open;
        return Toggle {
            at: outer.start,
            removed: source[outer.clone()].to_owned(),
            inserted: source[inner].to_owned(),
            selection: shifted(selection.start)..shifted(selection.end),
        };
    }
    let target = if selection.is_empty() {
        word_at(source, selection.start)
    } else {
        trimmed(source, selection.clone())
    };
    let text = &source[target.clone()];
    Toggle {
        at: target.start,
        removed: text.to_owned(),
        inserted: format!("{}{text}{}", wrap.open, wrap.close),
        selection: if text.is_empty() {
            target.start + open..target.start + open
        } else if target.contains(&selection.start) && selection.is_empty() {
            selection.start + open..selection.start + open
        } else {
            target.start + open..target.end + open
        },
    }
}

fn word_at(source: &str, at: usize) -> Range<usize> {
    let word = word_around(source, at, false);
    if word.start < at && at < word.end {
        word
    } else {
        at..at
    }
}

fn trimmed(source: &str, selection: Range<usize>) -> Range<usize> {
    let text = &source[selection.clone()];
    let head = text.len() - text.trim_start().len();
    let tail = text.len() - text.trim_end().len();
    if head == text.len() {
        return selection.start..selection.start;
    }
    selection.start + head..selection.end - tail
}

#[cfg(test)]
#[expect(
    clippy::single_range_in_vec_init,
    reason = "測試中的既有樣式範圍常只有一個"
)]
mod tests {
    use super::*;

    fn apply(source: &str, toggle: &Toggle) -> String {
        let mut text = source.to_owned();
        text.replace_range(
            toggle.at..toggle.at + toggle.removed.len(),
            &toggle.inserted,
        );
        text
    }

    fn toggled(source: &str, existing: &[Range<usize>], selection: Range<usize>) -> String {
        apply(
            source,
            &toggle_wrap(source, existing, selection, Wrap::BOLD),
        )
    }

    #[test]
    fn selection_is_wrapped_without_its_surrounding_spaces() {
        let toggle = toggle_wrap("a bc d", &[], 1..5, Wrap::BOLD);
        assert_eq!(apply("a bc d", &toggle), "a **bc** d");
        assert_eq!(toggle.selection, 4..6);
    }

    #[test]
    fn selection_inside_a_styled_range_removes_its_markers() {
        let source = "a **bc** d";
        let toggle = toggle_wrap(source, &[2..8], 4..6, Wrap::BOLD);
        assert_eq!(apply(source, &toggle), "a bc d");
        assert_eq!(toggle.selection, 2..4);
        assert_eq!(toggled(source, &[2..8], 5..5), "a bc d");
        let whole = toggle_wrap(source, &[2..8], 2..8, Wrap::BOLD);
        assert_eq!(apply(source, &whole), "a bc d");
        assert_eq!(whole.selection, 2..4);
    }

    #[test]
    fn caret_inside_a_word_wraps_the_word() {
        let toggle = toggle_wrap("ab cd", &[], 4..4, Wrap::BOLD);
        assert_eq!(apply("ab cd", &toggle), "ab **cd**");
        assert_eq!(toggle.selection, 6..6);
    }

    #[test]
    fn caret_between_words_inserts_an_empty_pair() {
        let toggle = toggle_wrap("ab cd", &[], 2..2, Wrap::ITALIC);
        assert_eq!(apply("ab cd", &toggle), "ab** cd");
        assert_eq!(toggle.selection, 3..3);
        assert_eq!(toggled("", &[], 0..0), "****");
    }

    #[test]
    fn opening_and_closing_markers_may_differ() {
        let wrap = Wrap {
            open: ">!",
            close: "!<",
        };
        let toggle = toggle_wrap("pw: hunter2", &[], 4..11, wrap);
        assert_eq!(apply("pw: hunter2", &toggle), "pw: >!hunter2!<");
        let source = "pw: >!hunter2!<";
        let toggle = toggle_wrap(source, &[4..15], 6..13, wrap);
        assert_eq!(apply(source, &toggle), "pw: hunter2");
    }
}
