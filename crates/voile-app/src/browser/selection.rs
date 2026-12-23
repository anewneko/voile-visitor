use iced::{Task, clipboard};

use super::tab::{Loaded, TabId};
use super::update::unless_typing;
use super::{Browser, Message};
use crate::editor;
use crate::render::{self, Selection};

impl Browser {
    pub(super) fn select(&mut self, selection: Option<Selection>) -> Task<Message> {
        self.active
            .map_or_else(Task::none, |id| self.select_in(id, selection))
    }

    pub(super) fn select_in(&mut self, id: TabId, selection: Option<Selection>) -> Task<Message> {
        let wrap = self.editor_message(id);
        let Some(loaded) = self.tab_mut(id).and_then(|tab| tab.content.loaded_mut()) else {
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
        task.map(wrap)
    }

    pub(super) fn select_all_key(&mut self) -> Task<Message> {
        let Some(whole) = self
            .active_loaded_mut()
            .filter(|loaded| !loaded.editor.is_editing())
            .and_then(|loaded| loaded.page.whole_selection())
        else {
            return Task::none();
        };
        unless_typing(move || Task::done(Message::Page(render::Message::Select(Some(whole)))))
    }

    pub(super) fn clear_selection(&mut self) -> bool {
        let Some(loaded) = self
            .active_loaded_mut()
            .filter(|loaded| loaded.page.has_selection())
        else {
            return false;
        };
        loaded.page.set_selection(None);
        true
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
        unless_typing(move || clipboard::write(text.clone()))
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        self.active_tab()?.content.loaded()?.page.selected_text()
    }

    fn active_loaded_mut(&mut self) -> Option<&mut Loaded> {
        self.active_tab_mut()?.content.loaded_mut()
    }
}
