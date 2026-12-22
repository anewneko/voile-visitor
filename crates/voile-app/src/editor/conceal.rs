use voile_core::document::{Document, SourceRange};
use voile_core::markup::{Marker, toggle_marker};

use super::history::{Change, Kind};
use super::inline;
use super::position;
use super::word::word_at;
use super::{State, Step};
use crate::render::Page;

impl State {
    pub(super) fn toggle_private(&mut self, document: &mut Document, page: &Page) -> Step {
        let Some(session) = &self.session else {
            return Step::default();
        };
        if !session.is_source() {
            return self.inline(document, page, inline::Action::Format(Marker::Private));
        }
        let start = session.range.start;
        let (position, selection) = session.cursor();
        let lines = session.lines();
        let head = position::offset_of(&lines, position);
        let tail = selection.map_or(head, |at| position::offset_of(&lines, at));
        let block = &document.source()[session.range.to_range()];
        let selected = SourceRange::new(head.min(tail), head.max(tail));
        let Some(toggled) = toggle_marker(block, selected, word_at(block, head), Marker::Private)
        else {
            return Step::default();
        };
        let edit = toggled.edit;
        let replaced = SourceRange::new(start + edit.range.start, start + edit.range.end);
        let end = session.range.end + edit.text.len() - replaced.len();
        let removed = document.source()[replaced.to_range()].to_owned();
        document
            .replace_range(replaced, &edit.text)
            .expect("替換範圍來自標記的位置，必在字元邊界");
        let cursor = start + toggled.selection.end;
        self.history.record(Change {
            at: replaced.start,
            removed,
            inserted: edit.text,
            cursor_before: start + head,
            cursor_after: cursor,
            kind: Kind::Other,
        });
        let mut step = self.settle(document, SourceRange::new(start, end), cursor, true);
        if !toggled.selection.is_empty() {
            self.reselect(Some(start + toggled.selection.start));
        }
        step.reveal = true;
        step
    }
}
