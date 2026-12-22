use iced::widget::text_editor::{Cursor, Position};
use voile_core::document::{Document, SourceRange};

use super::history::{Change, Kind};
use super::position::{self, LineSpan};
use super::{State, Step};

const INDENT: &str = "  ";

#[derive(Debug, Clone, Copy)]
struct Shift {
    new_start: usize,
    added: usize,
    removed: usize,
}

struct Plan {
    from: usize,
    to: usize,
    inserted: String,
    first: usize,
    shifts: Vec<Shift>,
}

impl Plan {
    fn new(block: &str, lines: &[LineSpan], first: usize, last: usize, outdent: bool) -> Self {
        let from = lines[first].start;
        let to = lines[last].start + lines[last].text;
        let mut inserted = String::with_capacity(to - from + INDENT.len() * (last - first + 1));
        let mut shifts = Vec::with_capacity(last - first + 1);
        for (index, span) in lines.iter().enumerate().take(last + 1).skip(first) {
            let text = &block[span.start..span.start + span.text];
            let new_start = from + inserted.len();
            let (added, removed) = if outdent {
                (0, removable(text))
            } else if text.is_empty() && first != last {
                (0, 0)
            } else {
                (INDENT.len(), 0)
            };
            inserted.push_str(&INDENT[..added]);
            inserted.push_str(&text[removed..]);
            if index < last {
                let end = span.start + span.text;
                inserted.push_str(&block[end..end + span.ending]);
            }
            shifts.push(Shift {
                new_start,
                added,
                removed,
            });
        }
        Self {
            from,
            to,
            inserted,
            first,
            shifts,
        }
    }

    fn moved(&self, lines: &[LineSpan], at: Position) -> usize {
        let old = position::offset_of(lines, at);
        match at
            .line
            .checked_sub(self.first)
            .and_then(|i| self.shifts.get(i))
        {
            Some(shift) => {
                let column = old - lines[at.line].start;
                shift.new_start + column + shift.added - column.min(shift.removed)
            }
            None if at.line < self.first => old,
            None => old + self.inserted.len() - (self.to - self.from),
        }
    }
}

impl State {
    pub(super) fn indent(&mut self, document: &mut Document, outdent: bool) -> Step {
        let Some(session) = &self.session else {
            return Step::default();
        };
        let range = session.range;
        let cursor = session.content.cursor();
        let lines = position::lines(&session.content);
        let block = &document.source()[range.to_range()];
        let (first, last) = touched(cursor);
        if last >= lines.len()
            || block.len() != lines.last().map_or(0, |l| l.start + l.text + l.ending)
        {
            return Step::default();
        }
        let plan = Plan::new(block, &lines, first, last, outdent);
        let removed = block[plan.from..plan.to].to_owned();
        if removed == plan.inserted {
            return Step::default();
        }
        let cursor_before = range.start + position::offset_of(&lines, cursor.position);
        let cursor_after = range.start + plan.moved(&lines, cursor.position);
        let anchor = cursor
            .selection
            .map(|at| range.start + plan.moved(&lines, at));
        let at = range.start + plan.from;
        document
            .replace_range(SourceRange::new(at, range.start + plan.to), &plan.inserted)
            .expect("範圍取自編輯框的行界，必在字元邊界");
        let end = range.end + plan.inserted.len() - removed.len();
        self.history.record(Change {
            at,
            removed,
            inserted: plan.inserted,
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
        self.reselect(anchor);
        step.reveal = true;
        step
    }

    pub(super) fn reselect(&mut self, anchor: Option<usize>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let range = session.range;
        let Some(anchor) = anchor.filter(|&at| range.start <= at && at <= range.end) else {
            return;
        };
        let lines = position::lines(&session.content);
        let selection = position::position_at(&lines, anchor - range.start);
        let position = session.content.cursor().position;
        if selection != position {
            session.content.move_to(Cursor {
                position,
                selection: Some(selection),
            });
        }
    }
}

fn touched(cursor: Cursor) -> (usize, usize) {
    let head = cursor.position;
    let Some(tail) = cursor.selection else {
        return (head.line, head.line);
    };
    let (start, end) = if (tail.line, tail.column) < (head.line, head.column) {
        (tail, head)
    } else {
        (head, tail)
    };
    let last = if end.line > start.line && end.column == 0 {
        end.line - 1
    } else {
        end.line
    };
    (start.line, last)
}

fn removable(text: &str) -> usize {
    if text.starts_with('\t') {
        1
    } else {
        text.bytes()
            .take(INDENT.len())
            .take_while(|&b| b == b' ')
            .count()
    }
}
