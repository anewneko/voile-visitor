use iced::widget::text_editor::{Action, Content, Edit, Motion, Position};
use voile_core::document::{Block, Document, SourceRange};

use super::history::{Change, Kind};
use super::position::{self, LineSpan};
use super::session;
use super::word;
use super::{Session, State, Step};

impl State {
    pub(super) fn act(&mut self, document: &mut Document, action: Action) -> Step {
        let Some(session) = &mut self.session else {
            return Step::default();
        };
        match action {
            Action::Edit(edit) => self.edit(document, edit),
            Action::Move(motion) => self.motion(document, motion),
            Action::Scroll { .. } => {
                session.content.perform(action);
                Step::default()
            }
            other => {
                word::perform(&mut session.content, other);
                self.history.seal();
                Step::default()
            }
        }
    }

    pub(super) fn delete_word(&mut self, document: &mut Document, backward: bool) -> Step {
        let Some(session) = &mut self.session else {
            return Step::default();
        };
        let (edit, motion) = if backward {
            (Edit::Backspace, Motion::WordLeft)
        } else {
            (Edit::Delete, Motion::WordRight)
        };
        let cursor = session.content.cursor();
        let lines = position::lines(&session.content);
        let edge = if backward {
            origin()
        } else {
            position::end_of(&lines)
        };
        if cursor.selection.is_none() && cursor.position != edge {
            word::perform(&mut session.content, Action::Select(motion));
        }
        self.edit(document, edit)
    }

    fn edit(&mut self, document: &mut Document, edit: Edit) -> Step {
        let Some(session) = &mut self.session else {
            return Step::default();
        };
        let cursor = session.content.cursor();
        let lines = position::lines(&session.content);
        let caret = cursor.selection.is_none();
        match edit {
            Edit::Backspace if caret && cursor.position == origin() => {
                return self.join_backward(document);
            }
            Edit::Delete if caret && cursor.position == position::end_of(&lines) => {
                return self.join_forward(document);
            }
            _ => {}
        }
        let kind = match &edit {
            Edit::Insert(c) if caret && *c != '\n' && *c != '\r' => Kind::Typing,
            Edit::Backspace | Edit::Delete if caret => Kind::Deleting,
            _ => Kind::Other,
        };
        let cursor_before = session.range.start + position::offset_of(&lines, cursor.position);
        session.content.perform(Action::Edit(edit));
        let raw = session.content.text();
        let range = session.range;
        let old = &document.source()[range.to_range()];
        let diff = position::diff(old, &raw);
        if diff.start == diff.old_end && diff.start == diff.new_end {
            return Step::default();
        }
        let removed = old[diff.start..diff.old_end].to_owned();
        let raw_inserted = &raw[diff.start..diff.new_end];
        let inserted = document.line_ending().normalize(raw_inserted).into_owned();
        let raw_cursor = position::offset_of(
            &position::lines(&session.content),
            session.content.cursor().position,
        );
        let cursor_after = range.start
            + if raw_cursor <= diff.start {
                raw_cursor
            } else if raw_cursor >= diff.new_end {
                raw_cursor + inserted.len() - raw_inserted.len()
            } else {
                let head = &raw[diff.start..raw_cursor];
                diff.start + document.line_ending().normalize(head).len()
            };
        let at = range.start + diff.start;
        let rebuild = inserted != raw_inserted;
        document
            .replace_range(SourceRange::new(at, range.start + diff.old_end), &inserted)
            .expect("範圍取自編輯框文字，必在字元邊界");
        let end = range.end - removed.len() + inserted.len();
        let reveal = kind == Kind::Other;
        self.history.record(Change {
            at,
            removed,
            inserted,
            cursor_before,
            cursor_after,
            kind,
        });
        let mut step = self.settle(
            document,
            SourceRange::new(range.start, end),
            cursor_after,
            rebuild,
        );
        step.reveal = reveal;
        step
    }

    pub(super) fn settle(
        &mut self,
        document: &Document,
        range: SourceRange,
        cursor: usize,
        rebuild: bool,
    ) -> Step {
        let settled = session::settle(document, range, cursor);
        if let Some(session) = &mut self.session {
            if settled == range && !rebuild {
                session.range = range;
            } else {
                *session = Session::new(document, settled, cursor);
            }
        }
        Step::changed()
    }

    fn join_backward(&mut self, document: &mut Document) -> Step {
        let Some(session) = &self.session else {
            return Step::default();
        };
        let range = session.range;
        let Some(join) = session::join_backward(document, range.start) else {
            return self.cross(document, Motion::Left);
        };
        let from = session::previous_block(document, range.start)
            .map_or(join.gap.start, |block| block.range().start);
        let shrunk = join.gap.len() - join.replacement.len();
        let cursor = join.gap.start + join.replacement.len();
        self.apply_join(document, &join, range.start, cursor);
        self.settle(
            document,
            SourceRange::new(from, range.end - shrunk),
            cursor,
            true,
        )
    }

    fn join_forward(&mut self, document: &mut Document) -> Step {
        let Some(session) = &self.session else {
            return Step::default();
        };
        let range = session.range;
        let Some(join) = session::join_forward(document, range.end) else {
            return self.cross(document, Motion::Right);
        };
        self.apply_join(document, &join, range.end, range.end);
        self.settle(
            document,
            SourceRange::new(range.start, range.end + join.replacement.len()),
            range.end,
            true,
        )
    }

    fn apply_join(
        &mut self,
        document: &mut Document,
        join: &session::Join,
        cursor_before: usize,
        cursor_after: usize,
    ) {
        let removed = document.source()[join.gap.to_range()].to_owned();
        document
            .replace_range(join.gap, &join.replacement)
            .expect("空白範圍取自區塊邊界，必在字元邊界");
        self.history.record(Change {
            at: join.gap.start,
            removed,
            inserted: join.replacement.clone(),
            cursor_before,
            cursor_after,
            kind: Kind::Other,
        });
    }

    fn motion(&mut self, document: &Document, motion: Motion) -> Step {
        let Some(session) = &mut self.session else {
            return Step::default();
        };
        self.history.seal();
        let before = session.content.cursor();
        word::perform(&mut session.content, Action::Move(motion));
        let stuck = before.selection.is_none() && session.content.cursor() == before;
        let crossing = matches!(
            motion,
            Motion::Up | Motion::Down | Motion::Left | Motion::Right
        );
        if stuck && crossing {
            self.cross(document, motion)
        } else {
            Step::default()
        }
    }

    fn cross(&mut self, document: &Document, motion: Motion) -> Step {
        let Some(session) = &mut self.session else {
            return Step::default();
        };
        self.history.seal();
        let cursor = session.content.cursor().position;
        let chars = session
            .content
            .line(cursor.line)
            .map_or(0, |line| position::char_column(&line.text, cursor.column));
        let backward = matches!(motion, Motion::Up | Motion::Left);
        let target = if backward {
            session::previous_block(document, session.range.start)
        } else {
            session::next_block(document, session.range.end)
        };
        let Some(range) = target.map(Block::range) else {
            return Step::default();
        };
        let content = Content::with_text(&document.source()[range.to_range()]);
        let lines = position::lines(&content);
        let position = landing(&content, &lines, motion, chars);
        let offset = range.start + position::offset_of(&lines, position);
        *session = Session::new(document, range, offset);
        Step::moved()
    }
}

fn origin() -> Position {
    Position { line: 0, column: 0 }
}

fn landing(content: &Content, lines: &[LineSpan], motion: Motion, chars: usize) -> Position {
    let line = match motion {
        Motion::Up => lines.len().saturating_sub(1),
        Motion::Down => 0,
        Motion::Left => return position::end_of(lines),
        _ => return origin(),
    };
    let column = content
        .line(line)
        .map_or(0, |text| position::byte_column(&text.text, chars));
    Position { line, column }
}
