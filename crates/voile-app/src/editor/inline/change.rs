use voile_core::document::SourceRange;
use voile_core::markup::{Marker, toggle_marker};

use super::edit::{self, Replacement};
use super::motion::{next_char, previous_char};
use super::state::{Effect, Inline, Leave};
use crate::editor::history::{Change, Kind};
use crate::editor::word::word_at;

impl Inline {
    pub(super) fn insert(&mut self, text: &str) -> Effect {
        let kind = if self.selection().is_some() || text.contains(['\n', '\r']) {
            Kind::Other
        } else {
            Kind::Typing
        };
        let text = self.ending.normalize(text).into_owned();
        self.type_text(&text, kind)
    }

    pub(super) fn paste(&mut self, text: &str) -> Effect {
        let text = self.ending.normalize(text).into_owned();
        self.type_text(&text, Kind::Other)
    }

    fn type_text(&mut self, text: &str, kind: Kind) -> Effect {
        let deletions = match self.selection() {
            Some(range) => edit::deletions(&self.source, &self.markup, &self.display, range),
            None => Vec::new(),
        };
        let replacement = edit::replacement(&self.source, &deletions, self.cursor, text);
        self.commit(replacement, kind)
    }

    pub(super) fn erase(&mut self, forward: bool) -> Effect {
        let range = if let Some(range) = self.selection() {
            range
        } else {
            let text = &self.display.text;
            let at = self.display.display_of(self.cursor);
            let other = if forward {
                next_char(text, at)
            } else {
                previous_char(text, at)
            };
            if other == at {
                return Effect::Leave(if forward {
                    Leave::JoinForward
                } else {
                    Leave::JoinBackward
                });
            }
            match self.display.char_source(at.min(other)..at.max(other)) {
                Some(range) => range,
                None => return Effect::None,
            }
        };
        let kind = if self.selection().is_some() {
            Kind::Other
        } else {
            Kind::Deleting
        };
        let deletions = edit::deletions(&self.source, &self.markup, &self.display, range.clone());
        let replacement = edit::replacement(&self.source, &deletions, range.start, "");
        self.commit(replacement, kind)
    }

    pub(super) fn delete_word(&mut self, backward: bool) -> Effect {
        if self.selection().is_none() {
            let target = self.word_target(!backward);
            if target != self.cursor {
                self.anchor = Some(self.cursor);
                self.cursor = target;
                self.refresh();
            }
        }
        self.erase(!backward)
    }

    pub(super) fn format(&mut self, marker: Marker) -> Effect {
        let selection = self.selection().unwrap_or(self.cursor..self.cursor);
        let word = word_at(&self.source, self.cursor);
        let Some(toggled) = toggle_marker(&self.source, selection.into(), word, marker) else {
            return Effect::None;
        };
        let range = toggled.edit.range.to_range();
        let SourceRange { start, end } = toggled.selection;
        let cursor_before = self.cursor;
        let at = range.start;
        let removed = self.source[range.clone()].to_owned();
        self.source.replace_range(range, &toggled.edit.text);
        self.cursor = end;
        self.anchor = (start < end).then_some(start);
        self.reparse();
        Effect::Edited(Change {
            at,
            removed,
            inserted: toggled.edit.text,
            cursor_before,
            cursor_after: end,
            kind: Kind::Other,
        })
    }

    fn commit(&mut self, replacement: Replacement, kind: Kind) -> Effect {
        if replacement.removed == replacement.inserted {
            return Effect::None;
        }
        let Replacement {
            at,
            removed,
            inserted,
            cursor,
        } = replacement;
        let cursor_before = self.cursor;
        self.source.replace_range(at..at + removed.len(), &inserted);
        self.cursor = cursor;
        self.anchor = None;
        self.reparse();
        Effect::Edited(Change {
            at,
            removed,
            inserted,
            cursor_before,
            cursor_after: cursor,
            kind,
        })
    }
}
