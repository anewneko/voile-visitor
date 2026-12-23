use iced::widget::text_editor::{Action, Content, Edit, Motion, Position};
use voile_core::document::{Block, Document, SourceRange};

use super::body::{self, Body, Session};
use super::history::{Change, Kind};
use super::position::{self, LineSpan};
use super::session;
use super::word;
use super::{State, Step};

impl State {
    pub(crate) fn has_selection(&self) -> bool {
        self.session.as_ref().is_some_and(Session::has_selection)
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        self.session.as_ref()?.selected_text()
    }

    pub(super) fn act(&mut self, document: &mut Document, action: Action) -> Step {
        if self
            .session
            .as_ref()
            .is_some_and(|session| !session.is_source())
        {
            return self.adapted(document, action);
        }
        let Some((_, content)) = self.source_body() else {
            return Step::default();
        };
        match action {
            Action::Edit(edit) => self.edit(document, edit),
            Action::Move(motion) => self.motion(document, motion),
            Action::Scroll { .. } => {
                content.perform(action);
                Step::default()
            }
            other => {
                word::perform(content, other);
                self.history.seal();
                Step::default()
            }
        }
    }

    pub(super) fn source_body(&mut self) -> Option<(SourceRange, &mut Content)> {
        match self.session.as_mut()? {
            Session {
                range,
                body: Body::Source(content),
                ..
            } => Some((*range, content)),
            _ => None,
        }
    }

    pub(super) fn delete_word(&mut self, document: &mut Document, backward: bool) -> Step {
        if self
            .session
            .as_ref()
            .is_some_and(|session| !session.is_source())
        {
            return self.perform_inline(document, super::inline::Action::DeleteWord { backward });
        }
        let Some((_, content)) = self.source_body() else {
            return Step::default();
        };
        let (edit, motion) = if backward {
            (Edit::Backspace, Motion::WordLeft)
        } else {
            (Edit::Delete, Motion::WordRight)
        };
        let cursor = content.cursor();
        let lines = position::lines(content);
        let edge = if backward {
            origin()
        } else {
            position::end_of(&lines)
        };
        if cursor.selection.is_none() && cursor.position != edge {
            word::perform(content, Action::Select(motion));
        }
        self.edit(document, edit)
    }

    fn edit(&mut self, document: &mut Document, edit: Edit) -> Step {
        let Some((range, content)) = self.source_body() else {
            return Step::default();
        };
        let cursor = content.cursor();
        let lines = position::lines(content);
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
        let cursor_before = range.start + position::offset_of(&lines, cursor.position);
        content.perform(Action::Edit(edit));
        let raw = content.text();
        let old = &document.source()[range.to_range()];
        let diff = position::diff(old, &raw);
        if diff.start == diff.old_end && diff.start == diff.new_end {
            return Step::default();
        }
        let removed = old[diff.start..diff.old_end].to_owned();
        let raw_inserted = &raw[diff.start..diff.new_end];
        let inserted = document.line_ending().normalize(raw_inserted).into_owned();
        let raw_cursor = position::offset_of(&position::lines(content), content.cursor().position);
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
        if self.is_whole() {
            self.refit(document, None, cursor);
            return Step::changed();
        }
        let settled = session::settle(document, range, cursor);
        let Some(source) = self.session.as_ref().map(Session::is_source) else {
            return Step::changed();
        };
        let keep = settled == range && !rebuild && (source || body::wants_inline(document, range));
        if keep {
            if let Some(session) = &mut self.session {
                session.range = range;
            }
        } else {
            self.session = Some(self.session_at(document, settled, Some(cursor), source));
        }
        Step::changed()
    }

    pub(super) fn join_backward(&mut self, document: &mut Document) -> Step {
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

    pub(super) fn join_forward(&mut self, document: &mut Document) -> Step {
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
        let Some((_, content)) = self.source_body() else {
            return Step::default();
        };
        let before = content.cursor();
        word::perform(content, Action::Move(motion));
        let stuck = before.selection.is_none() && content.cursor() == before;
        self.history.seal();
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

    pub(super) fn cross(&mut self, document: &Document, motion: Motion) -> Step {
        let Some(session) = &self.session else {
            return Step::default();
        };
        self.history.seal();
        let chars = session.column();
        let backward = matches!(motion, Motion::Up | Motion::Left);
        let target = if backward {
            session::previous_block(document, session.range.start)
        } else {
            session::next_block(document, session.range.end)
        };
        let Some(range) = target.map(Block::range) else {
            return Step::default();
        };
        let text = &document.source()[range.to_range()];
        let lines = position::lines_of(text);
        let offset = range.start + landing(text, &lines, motion, chars);
        self.session = Some(self.session_at(document, range, Some(offset), false));
        Step::moved()
    }
}

fn origin() -> Position {
    Position { line: 0, column: 0 }
}

fn landing(text: &str, lines: &[LineSpan], motion: Motion, chars: usize) -> usize {
    let line = match motion {
        Motion::Up => lines.len().saturating_sub(1),
        Motion::Down => 0,
        Motion::Left => return position::offset_of(lines, position::end_of(lines)),
        _ => return 0,
    };
    lines.get(line).map_or(0, |span| {
        span.start + position::byte_column(&text[span.start..span.start + span.text], chars)
    })
}
