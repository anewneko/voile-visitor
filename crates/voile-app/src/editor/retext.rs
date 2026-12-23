use voile_core::document::{Document, SourceRange};

use super::history::{Change, Kind};
use super::{State, Step};

impl State {
    pub(super) fn retext(&mut self, document: &mut Document, text: &str) -> Step {
        let old = document.source();
        let Some((range, inserted)) = difference(old, text) else {
            return Step::default();
        };
        let removed = old[range.to_range()].to_owned();
        let inserted = inserted.to_owned();
        let whole = self.is_whole();
        let selected = self.selected_offsets().filter(|_| whole);
        if !whole {
            self.session = None;
        }
        self.history.seal();
        document
            .replace_range(range, &inserted)
            .expect("差異範圍以字元為單位計算，必在字元邊界");
        let moved = |at: usize| {
            if at < range.end {
                at.min(range.start)
            } else {
                at - removed.len() + inserted.len()
            }
        };
        let kept = selected.map(|(anchor, cursor)| (anchor.map(moved), moved(cursor)));
        self.history.record(Change {
            at: range.start,
            removed,
            cursor_before: range.start,
            cursor_after: range.start + inserted.len(),
            inserted,
            kind: Kind::Other,
        });
        if let Some((anchor, cursor)) = kept {
            self.refit(document, anchor, cursor);
        }
        Step::changed()
    }
}

fn difference<'a>(old: &str, new: &'a str) -> Option<(SourceRange, &'a str)> {
    if old == new {
        return None;
    }
    let prefix: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let room = old.len().min(new.len()) - prefix;
    let mut suffix = 0;
    for (a, b) in old[prefix..].chars().rev().zip(new[prefix..].chars().rev()) {
        if a != b || suffix + a.len_utf8() > room {
            break;
        }
        suffix += a.len_utf8();
    }
    let range = SourceRange::new(prefix, old.len() - suffix);
    Some((range, &new[prefix..new.len() - suffix]))
}

#[cfg(test)]
mod tests {
    use super::difference;

    fn diff(old: &str, new: &str) -> Option<(usize, usize, String)> {
        difference(old, new).map(|(range, text)| (range.start, range.end, text.to_owned()))
    }

    #[test]
    fn only_the_changed_span_is_replaced() {
        assert_eq!(diff("abc", "abc"), None);
        assert_eq!(
            diff(
                "---\ntags: [a]\n---\n本文",
                "---\ntags: [a, 筆記]\n---\n本文"
            ),
            Some((12, 12, ", 筆記".to_owned()))
        );
        assert_eq!(diff("aXa", "aa"), Some((1, 2, String::new())));
        assert_eq!(diff("aa", "aaa"), Some((2, 2, "a".to_owned())));
    }

    #[test]
    fn multibyte_characters_are_never_split() {
        assert_eq!(diff("標籤甲", "標記甲"), Some((3, 6, "記".to_owned())));
        assert_eq!(diff("中", "丫"), Some((0, 3, "丫".to_owned())));
    }
}
