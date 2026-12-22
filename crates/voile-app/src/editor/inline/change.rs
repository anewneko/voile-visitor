use super::edit::{self, Replacement};
use super::format::{self, Wrap};
use super::markup::Decoration;
use super::motion::{next_char, previous_char};
use super::state::{Effect, Format, Inline, Leave};
use crate::editor::history::{Change, Kind};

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

    pub(super) fn format(&mut self, format: Format) -> Effect {
        let (decoration, wrap) = match format {
            Format::Bold => (Decoration::Strong, Wrap::BOLD),
            Format::Italic => (Decoration::Emphasis, Wrap::ITALIC),
        };
        let selection = self.selection().unwrap_or(self.cursor..self.cursor);
        let toggle = format::toggle_wrap(
            &self.source,
            &self.markup.outers(decoration),
            selection,
            wrap,
        );
        let cursor_before = self.cursor;
        let end = toggle.at + toggle.removed.len();
        self.source.replace_range(toggle.at..end, &toggle.inserted);
        self.cursor = toggle.selection.end;
        self.anchor = (!toggle.selection.is_empty()).then_some(toggle.selection.start);
        self.reparse();
        Effect::Edited(Change {
            at: toggle.at,
            removed: toggle.removed,
            inserted: toggle.inserted,
            cursor_before,
            cursor_after: self.cursor,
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
