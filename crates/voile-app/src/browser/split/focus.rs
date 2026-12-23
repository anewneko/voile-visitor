use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{self, Id, Operation};
use iced::{Rectangle, Task};

use super::Half;
use crate::browser::tab::TabId;
use crate::browser::{Browser, Message, find, tagging};
use crate::editor;
use crate::render;

impl Browser {
    pub(super) fn focus_half(&mut self, half: Half) -> Task<Message> {
        match self.split {
            Some(split) if split.focus != half => self.focus_other(),
            _ => Task::none(),
        }
    }

    pub(in crate::browser) fn switch_half(&mut self) -> Task<Message> {
        if self.split.is_none() {
            return Task::none();
        }
        self.focus_other().chain(self.focus_editor())
    }

    pub(in crate::browser) fn focus_other(&mut self) -> Task<Message> {
        let (Some(split), Some(active)) = (&mut self.split, self.active) else {
            return Task::none();
        };
        self.active = Some(split.other);
        split.other = active;
        split.focus = split.focus.opposite();
        self.sync_address();
        widget::operate(LeaveOther)
    }

    pub(in crate::browser) fn enter_half(&mut self, message: Message) -> (Message, Task<Message>) {
        let Message::On(id, inner) = message else {
            return (message, Task::none());
        };
        if self.active == Some(id) {
            return (*inner, Task::none());
        }
        if stays_put(&inner) || !self.is_shown(id) {
            return (Message::On(id, inner), Task::none());
        }
        let focused = self.focus_other();
        (*inner, focused)
    }

    pub(in crate::browser) fn on_tab(&mut self, id: TabId, message: Message) -> Task<Message> {
        match message {
            Message::Page(render::Message::Select(Some(selection))) => {
                self.select_in(id, Some(selection))
            }
            Message::Editor(message) if stays(&message) => self.edit_in(id, message),
            message @ Message::MiddleClick(_) => self.dispatch(message),
            _ => Task::none(),
        }
    }

    pub(in crate::browser) fn editor_message(
        &self,
        id: TabId,
    ) -> impl Fn(editor::Message) -> Message + Send + 'static {
        let split = self.split.is_some();
        move |message| {
            let message = Message::Editor(message);
            if split {
                Message::On(id, Box::new(message))
            } else {
                message
            }
        }
    }
}

fn stays(message: &editor::Message) -> bool {
    !matches!(
        message,
        editor::Message::Open { .. } | editor::Message::OpenEmpty
    )
}

fn stays_put(message: &Message) -> bool {
    match message {
        Message::Page(render::Message::Select(_)) | Message::MiddleClick(_) => true,
        Message::Editor(message) => stays(message),
        _ => false,
    }
}

struct LeaveOther;

impl<T> Operation<T> for LeaveOther {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        let left = id.is_some_and(|id| {
            *id == editor::other_id()
                || *id == find::half_input_id(false)
                || *id == tagging::input_id(false)
        });
        if left {
            state.unfocus();
        }
    }
}
