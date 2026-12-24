use std::any::Any;

use iced::Task;
use iced::advanced::widget::operation::{Focusable, Outcome};
use iced::advanced::widget::{self, Operation};
use iced::{Rectangle, widget::Id};

use super::menu::Composition;
use super::{Browser, Message};
use crate::conflict::{Choice, Prompt};
use crate::editor::{self, EDITOR_ID};

impl Browser {
    pub(super) fn escape(&mut self) -> Task<Message> {
        let editing = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| {
                loaded.editor.is_editing()
                    && !loaded.editor.is_whole()
                    && !matches!(loaded.prompt, Some(Prompt::Compare(_)))
            });
        if !editing {
            return self.escape_from(false);
        }
        widget::operate(Keyboard::default()).then(|keyboard: Keyboard| {
            if keyboard.composing {
                Task::none()
            } else {
                Task::done(Message::EscapeFrom {
                    editor: keyboard.in_editor,
                })
            }
        })
    }

    pub(super) fn escape_from(&mut self, editor: bool) -> Task<Message> {
        if editor {
            return self.leave_editor();
        }
        let cancellable = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .and_then(|loaded| loaded.prompt.as_ref())
            .is_some_and(Prompt::cancellable);
        match self.active {
            Some(id) if cancellable => self.choose(id, Choice::Cancel),
            _ => {
                if !self.close_find() && !self.clear_selection() {
                    self.clear_active_marks();
                }
                Task::none()
            }
        }
    }

    fn leave_editor(&mut self) -> Task<Message> {
        let Some(id) = self.active else {
            return Task::none();
        };
        let wrap = self.editor_message(id);
        let Some(loaded) = self.tab_mut(id).and_then(|tab| tab.content.loaded_mut()) else {
            return Task::none();
        };
        let (task, _) = loaded.editor.update(
            &mut loaded.document,
            &mut loaded.page,
            editor::Message::Close,
        );
        task.map(wrap)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Keyboard {
    in_editor: bool,
    composing: bool,
}

impl Operation<Keyboard> for Keyboard {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Keyboard>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.in_editor |= state.is_focused() && id == Some(&Id::new(EDITOR_ID));
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(composition) = state.downcast_ref::<Composition>() {
            self.composing |= composition.is_active();
        }
    }

    fn finish(&self) -> Outcome<Keyboard> {
        Outcome::Some(*self)
    }
}
