use iced::widget::operation;
use iced::{Task, clipboard};

use super::tab::Loaded;
use super::{Browser, Message};
use crate::editor;
use crate::render::Selection;

impl Browser {
    pub(super) fn select(&mut self, selection: Option<Selection>) -> Task<Message> {
        let Some(loaded) = self.active_loaded_mut() else {
            return Task::none();
        };
        loaded.page.set_selection(selection);
        if !loaded.page.has_selection() || !loaded.editor.is_editing() {
            return Task::none();
        }
        let (task, _) = loaded.editor.update(
            &mut loaded.document,
            &mut loaded.page,
            editor::Message::Close,
        );
        task.map(Message::Editor)
    }

    pub(super) fn toggle_task(&mut self, block: usize, at: usize) -> Task<Message> {
        let Some(block) = self
            .active_loaded_mut()
            .and_then(|loaded| loaded.page.block_id(block))
        else {
            return Task::none();
        };
        self.edit(editor::Message::ToggleTask { block, at })
    }

    pub(super) fn copy_key(&self) -> Task<Message> {
        let Some(text) = self.selected_text() else {
            return Task::none();
        };
        operation::is_focused(Self::address_id()).then(move |address| {
            if address {
                Task::none()
            } else {
                clipboard::write(text.clone())
            }
        })
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        self.active_tab()?.content.loaded()?.page.selected_text()
    }

    fn active_loaded_mut(&mut self) -> Option<&mut Loaded> {
        self.active_tab_mut()?.content.loaded_mut()
    }
}
