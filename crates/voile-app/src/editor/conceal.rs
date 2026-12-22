use voile_core::document::{Document, SourceRange};
use voile_core::markup::{TextEdit, apply_edits};
use voile_core::privacy;

use super::history::{Change, Kind};
use super::position;
use super::{State, Step};

impl State {
    pub(super) fn toggle_private(&mut self, document: &mut Document) -> Step {
        let Some(session) = &self.session else {
            return Step::default();
        };
        let range = session.range;
        let cursor = session.content.cursor();
        let Some(tail) = cursor.selection else {
            return Step::default();
        };
        let lines = position::lines(&session.content);
        let head = position::offset_of(&lines, cursor.position);
        let tail = position::offset_of(&lines, tail);
        let block = &document.source()[range.to_range()];
        let Some(edits) = privacy::toggle_private(block, &[SourceRange::new(head, tail)]) else {
            return Step::default();
        };
        let (Some(from), Some(to)) = (
            edits.iter().map(|edit| edit.range.start).min(),
            edits.iter().map(|edit| edit.range.end).max(),
        ) else {
            return Step::default();
        };
        let changed = apply_edits(block, &edits);
        let removed = block[from..to].to_owned();
        let inserted = changed[from..changed.len() - (block.len() - to)].to_owned();
        let cursor_before = range.start + head;
        let cursor_after = range.start + shifted(head, &edits);
        let anchor = range.start + shifted(tail, &edits);
        document
            .replace_range(
                SourceRange::new(range.start + from, range.start + to),
                &inserted,
            )
            .expect("替換範圍來自標記的位置，必在字元邊界");
        let end = range.start + changed.len();
        self.history.record(Change {
            at: range.start + from,
            removed,
            inserted,
            cursor_before,
            cursor_after,
            kind: Kind::Other,
        });
        let mut step = self.settle(
            document,
            SourceRange::new(range.start, end),
            cursor_after,
            true,
        );
        self.reselect(Some(anchor));
        step.reveal = true;
        step
    }
}

fn shifted(at: usize, edits: &[TextEdit]) -> usize {
    edits.iter().fold(at, |moved, edit| {
        let grown = edit.text.len().cast_signed() - edit.range.len().cast_signed();
        let delta = if edit.range.end <= at {
            grown
        } else if edit.range.start < at {
            grown / 2
        } else {
            0
        };
        moved.saturating_add_signed(delta)
    })
}
