use iced::Task;
use iced::widget::text_editor::{Action as EditorAction, Motion};
use voile_core::document::{Document, SourceRange};

use super::adapt::adapt;
use super::state::{Action, Effect, Leave};
use crate::editor::body::{Body, Session};
use crate::editor::history::{Change, Kind};
use crate::editor::{State, Step};
use crate::render::Page;

impl State {
    pub(in crate::editor) fn adapted(
        &mut self,
        document: &mut Document,
        action: EditorAction,
    ) -> Step {
        let Some(Session {
            body: Body::Inline(inline),
            ..
        }) = &self.session
        else {
            return Step::default();
        };
        let mut total = Step::default();
        for action in adapt(inline, action) {
            let step = self.perform_inline(document, action);
            total = merge(total, step);
        }
        total
    }

    pub(in crate::editor) fn inline(
        &mut self,
        document: &mut Document,
        page: &Page,
        action: Action,
    ) -> Step {
        if let Some(session) = &mut self.session {
            session.pending = None;
        }
        match action {
            Action::Escape => {
                self.session = None;
                self.history.seal();
                Step::default()
            }
            Action::Scroll(dy) => Step {
                task: Some(page.scroll_by(dy)),
                ..Step::default()
            },
            other => self.perform_inline(document, other),
        }
    }

    pub(in crate::editor) fn perform_inline(
        &mut self,
        document: &mut Document,
        action: Action,
    ) -> Step {
        if let Action::Indent { outdent } = action {
            return self.indent(document, outdent);
        }
        let Some(Session {
            range,
            body: Body::Inline(inline),
            ..
        }) = &mut self.session
        else {
            return Step::default();
        };
        let range = *range;
        match inline.perform(action) {
            Effect::None => Step::default(),
            Effect::Moved => {
                self.history.seal();
                Step::default()
            }
            Effect::Edited(change) => self.record_inline(document, range, change),
            Effect::Leave(leave) => match leave {
                Leave::Left => self.cross(document, Motion::Left),
                Leave::Right => self.cross(document, Motion::Right),
                Leave::Up => self.cross(document, Motion::Up),
                Leave::Down => self.cross(document, Motion::Down),
                Leave::JoinBackward => self.join_backward(document),
                Leave::JoinForward => self.join_forward(document),
            },
        }
    }

    fn record_inline(
        &mut self,
        document: &mut Document,
        range: SourceRange,
        mut change: Change,
    ) -> Step {
        let at = range.start + change.at;
        document
            .replace_range(
                SourceRange::new(at, at + change.removed.len()),
                &change.inserted,
            )
            .expect("行內編輯的範圍取自區塊原文，必在字元邊界");
        let end = range.end - change.removed.len() + change.inserted.len();
        let reveal = change.kind == Kind::Other;
        let cursor = range.start + change.cursor_after;
        change.at = at;
        change.cursor_before += range.start;
        change.cursor_after = cursor;
        self.history.record(change);
        let mut step = self.settle(document, SourceRange::new(range.start, end), cursor, false);
        step.reveal = reveal;
        step
    }
}

fn merge(first: Step, second: Step) -> Step {
    let task = match (first.task, second.task) {
        (Some(a), Some(b)) => Some(Task::batch([a, b])),
        (a, b) => a.or(b),
    };
    Step {
        task,
        changed: first.changed || second.changed,
        reveal: first.reveal || second.reveal,
    }
}
