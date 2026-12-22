use iced::widget::{button, text, tooltip};
use iced::{Element, Task};

use super::view::{BAR_TEXT_SIZE, hint};
use super::{Browser, Message};
use crate::editor;
use crate::theme;

pub(super) const LOCKED: &str = "此分頁已鎖定編輯（Ctrl+E 解除）";
const UNLOCKED: &str = "已解除鎖定，點區塊即可編輯";

impl Browser {
    pub(super) fn toggle_lock(&mut self) -> Task<Message> {
        let Some(tab) = self.active_tab_mut().filter(|tab| tab.is_document()) else {
            return Task::none();
        };
        tab.locked = !tab.locked;
        let locked = tab.locked;
        let task = match tab.content.loaded_mut().filter(|_| locked) {
            Some(loaded) => {
                let (task, _) = loaded.editor.update(
                    &mut loaded.document,
                    &mut loaded.page,
                    editor::Message::Close,
                );
                task.map(Message::Editor)
            }
            None => Task::none(),
        };
        self.status = Some(if locked { LOCKED } else { UNLOCKED }.to_owned());
        task
    }

    pub(super) fn refuses_edit(&mut self, message: &editor::Message) -> bool {
        if !self.active_locked()
            || matches!(message, editor::Message::Close | editor::Message::Retext(_))
        {
            return false;
        }
        if matches!(
            message,
            editor::Message::Open { .. }
                | editor::Message::OpenEmpty
                | editor::Message::Undo
                | editor::Message::Redo
                | editor::Message::ToggleTask { .. }
        ) {
            self.status = Some(LOCKED.to_owned());
        }
        true
    }

    pub(super) fn lock_button(&self) -> Element<'_, Message> {
        let locked = self.active_locked();
        let (label, tip) = if locked {
            ("解除鎖定", "解除鎖定，點區塊即可編輯（Ctrl+E）")
        } else {
            ("鎖定編輯", "鎖定這個分頁，點區塊不會進入編輯（Ctrl+E）")
        };
        let toggle = button(text(label).size(BAR_TEXT_SIZE))
            .on_press_maybe(self.active_document().map(|_| Message::ToggleLock))
            .padding([5, 10])
            .style(if locked {
                theme::style::primary_button
            } else {
                theme::style::secondary_button
            });
        tooltip(toggle, hint(tip), tooltip::Position::Bottom).into()
    }

    pub(super) fn active_locked(&self) -> bool {
        self.active_tab()
            .is_some_and(|tab| tab.locked && tab.is_document())
    }
}
