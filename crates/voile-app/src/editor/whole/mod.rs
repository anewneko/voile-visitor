mod caret;
mod face;
mod probe;
mod sheet;
mod view;

use std::sync::Arc;

use iced::Task;
use iced::widget::text_editor::{Action, Content, Edit, Motion};
use iced::widget::{Id, operation};
use voile_core::document::{Document, SourceRange};

use super::body::{self, Body, Session};
use super::history::{Change, Kind};
use super::session::content_start;
use super::{EDITOR_ID, Message, State, Step, position, word};
use crate::render::Page;
use probe::Probe;

pub(super) use view::view;

const CHUNK: usize = 16 * 1024;

pub(super) struct Whole {
    pub(super) content: Content<Probe>,
    pub(super) touched: bool,
    arrived: bool,
    caret: Id,
}

impl Whole {
    fn new(text: &str, cursor: usize, touched: bool) -> Self {
        let mut content = filled(text);
        body::select(&mut content, None, cursor);
        Self {
            content,
            touched,
            arrived: false,
            caret: Id::unique(),
        }
    }
}

fn filled(text: &str) -> Content<Probe> {
    let mut content = Content::new();
    let mut rest = text;
    while !rest.is_empty() {
        let cut = rest.ceil_char_boundary(CHUNK.min(rest.len()));
        let cut = rest[cut..].find('\n').map_or(rest.len(), |at| cut + at + 1);
        paste(&mut content, &rest[..cut]);
        rest = &rest[cut..];
    }
    content
}

fn paste(content: &mut Content<Probe>, text: &str) {
    content.perform(Action::Edit(Edit::Paste(Arc::new(text.to_owned()))));
}

impl State {
    pub(crate) fn is_whole(&self) -> bool {
        matches!(&self.session, Some(session) if matches!(session.body, Body::Whole(_)))
    }

    pub(crate) fn open_whole(&mut self, document: &Document, cursor: usize, touched: bool) {
        self.history.seal();
        let range = SourceRange::new(content_start(document), document.source().len());
        let text = &document.source()[range.to_range()];
        let cursor = cursor.saturating_sub(range.start);
        self.session = Some(Session {
            range,
            body: Body::Whole(Whole::new(text, cursor, touched)),
            pending: None,
        });
    }

    pub(crate) fn close_whole(&mut self) -> Option<usize> {
        let cursor = self.cursor();
        self.session = None;
        self.history.seal();
        cursor
    }

    pub(crate) fn arrive(&mut self, document: &Document, at: usize) {
        if self.is_whole() {
            self.history.seal();
            self.refit(document, None, at);
        }
        if let Some(Session {
            body: Body::Whole(whole),
            ..
        }) = &mut self.session
        {
            whole.touched = false;
            whole.arrived = true;
        }
    }

    pub(crate) fn follow_source(&mut self, document: &Document) {
        let Some((session, (anchor, cursor))) = self
            .session
            .as_ref()
            .filter(|session| matches!(session.body, Body::Whole(_)))
            .zip(self.selected_offsets())
        else {
            return;
        };
        let (from, to) = (session.range.start, content_start(document));
        let diff = position::diff(&session.text(), &document.source()[to..]);
        let moved = |at: usize| to + diff.follow(at - from);
        let (anchor, cursor) = (anchor.map(moved), moved(cursor));
        self.history.seal();
        self.refit(document, anchor, cursor);
    }

    pub(crate) fn reloaded(&mut self, document: &Document) {
        let session = self
            .session
            .take()
            .filter(|session| matches!(session.body, Body::Whole(_)));
        *self = Self {
            session,
            ..Self::new(document)
        };
        self.follow_source(document);
    }

    pub(crate) fn reveal_arrival(&self, page: &Page) -> Task<Message> {
        match &self.session {
            Some(Session {
                body: Body::Whole(whole),
                ..
            }) if whole.arrived => caret::reveal(page, &whole.caret),
            _ => Task::none(),
        }
    }

    pub(crate) fn reveal_caret(&self, page: &Page) -> Task<Message> {
        match &self.session {
            Some(Session {
                body: Body::Whole(whole),
                ..
            }) => caret::reveal(page, &whole.caret),
            _ => Task::none(),
        }
    }

    pub(super) fn selected_offsets(&self) -> Option<(Option<usize>, usize)> {
        let session = self.session.as_ref()?;
        let (position, selection) = session.cursor();
        let lines = session.lines();
        let at = |position| session.range.start + position::offset_of(&lines, position);
        Some((selection.map(at), at(position)))
    }

    pub(super) fn refit(&mut self, document: &Document, anchor: Option<usize>, cursor: usize) {
        let Some(Session {
            range,
            body: Body::Whole(whole),
            ..
        }) = &mut self.session
        else {
            return;
        };
        *range = SourceRange::new(content_start(document), document.source().len());
        let text = &document.source()[range.to_range()];
        let shown = whole.content.text();
        let diff = position::diff(&shown, text);
        if diff.start < diff.old_end || diff.start < diff.new_end {
            body::select(&mut whole.content, Some(diff.start), diff.old_end);
            if diff.start == diff.new_end {
                whole.content.perform(Action::Edit(Edit::Backspace));
            } else {
                paste(&mut whole.content, &text[diff.start..diff.new_end]);
            }
            if whole.content.text() != text {
                whole.content = filled(text);
            }
        }
        let inside = |at: usize| at.saturating_sub(range.start);
        body::select(&mut whole.content, anchor.map(inside), inside(cursor));
    }

    pub(super) fn update_whole(
        &mut self,
        document: &mut Document,
        page: &mut Page,
        message: Message,
    ) -> (Task<Message>, bool) {
        let Some(Session {
            body: Body::Whole(whole),
            ..
        }) = &mut self.session
        else {
            return (Task::none(), false);
        };
        let caret = whole.caret.clone();
        whole.touched |= !matches!(
            message,
            Message::Close
                | Message::Focus
                | Message::Retext(_)
                | Message::PageKey { .. }
                | Message::Action(Action::Scroll { .. })
        );
        whole.arrived &= !whole.touched;
        let step = match message {
            Message::Action(action) => self.act_whole(document, action),
            Message::DeleteWord { backward } => self.delete_word_in_whole(document, backward),
            Message::MoveRows { rows, down, select } => {
                let motion = if down { Motion::Down } else { Motion::Up };
                let action = if select { Action::Select } else { Action::Move };
                for _ in 0..rows {
                    whole.content.perform(action(motion));
                }
                self.history.seal();
                Step::moved()
            }
            Message::Indent { outdent } => self.indent(document, outdent),
            Message::Undo => self.restore(document, false),
            Message::Redo => self.restore(document, true),
            Message::Retext(text) => self.retext(document, &text),
            Message::TogglePrivate => self.toggle_private(document, page),
            Message::PageKey { down, select } => Step {
                task: Some(caret::turn_page(page, &caret, down, select)),
                ..Step::default()
            },
            Message::Focus => Step {
                task: Some(operation::focus(EDITOR_ID)),
                ..Step::default()
            },
            Message::Open { .. }
            | Message::OpenEmpty
            | Message::ClickAt { .. }
            | Message::Inline(_)
            | Message::Close
            | Message::ToggleTask { .. } => Step::default(),
        };
        if step.changed {
            page.sync(document);
            self.modified = document.source() != self.baseline;
        }
        let mut tasks: Vec<_> = step.task.into_iter().collect();
        if step.reveal {
            tasks.push(caret::reveal(page, &caret));
        }
        (Task::batch(tasks), step.changed)
    }

    fn whole_body(&mut self) -> Option<(SourceRange, &mut Content<Probe>)> {
        match self.session.as_mut()? {
            Session {
                range,
                body: Body::Whole(whole),
                ..
            } => Some((*range, &mut whole.content)),
            _ => None,
        }
    }

    fn delete_word_in_whole(&mut self, document: &mut Document, backward: bool) -> Step {
        let Some((_, content)) = self.whole_body() else {
            return Step::default();
        };
        let (edit, motion) = if backward {
            (Edit::Backspace, Motion::WordLeft)
        } else {
            (Edit::Delete, Motion::WordRight)
        };
        if content.cursor().selection.is_none() {
            let before = content.cursor();
            word::perform(content, Action::Select(motion));
            if content.cursor().position == before.position {
                body::select_at(content, before.position);
                return Step::default();
            }
        }
        self.act_whole(document, Action::Edit(edit))
    }

    fn act_whole(&mut self, document: &mut Document, action: Action) -> Step {
        let Some((range, content)) = self.whole_body() else {
            return Step::default();
        };
        let Action::Edit(edit) = action else {
            let reveal = matches!(action, Action::Move(_) | Action::Select(_));
            word::perform(content, action);
            self.history.seal();
            return Step {
                reveal,
                ..Step::default()
            };
        };
        let ending = document.line_ending();
        let edit = match edit {
            Edit::Enter => Edit::Paste(Arc::new(ending.normalize("\n").into_owned())),
            Edit::Paste(text) => Edit::Paste(Arc::new(ending.normalize(&text).into_owned())),
            other => other,
        };
        let cursor = content.cursor();
        let caret = cursor.selection.is_none();
        let kind = match &edit {
            Edit::Insert(_) if caret => Kind::Typing,
            Edit::Backspace | Edit::Delete if caret => Kind::Deleting,
            _ => Kind::Other,
        };
        let cursor_before =
            range.start + position::offset_of(&position::lines(content), cursor.position);
        content.perform(Action::Edit(edit));
        let shown = content.text();
        let old = &document.source()[range.to_range()];
        let diff = position::diff(old, &shown);
        if diff.start == diff.old_end && diff.start == diff.new_end {
            return Step::moved();
        }
        let at = range.start + diff.start;
        let removed = old[diff.start..diff.old_end].to_owned();
        let inserted = shown[diff.start..diff.new_end].to_owned();
        let after = position::offset_of(&position::lines(content), content.cursor().position);
        document
            .replace_range(SourceRange::new(at, at + removed.len()), &inserted)
            .expect("範圍取自編輯框文字，必在字元邊界");
        let end = range.end - removed.len() + inserted.len();
        self.history.record(Change {
            at,
            removed,
            inserted,
            cursor_before,
            cursor_after: range.start + after,
            kind,
        });
        if let Some(session) = &mut self.session {
            session.range = SourceRange::new(range.start, end);
        }
        Step {
            changed: true,
            reveal: true,
            task: None,
        }
    }
}
