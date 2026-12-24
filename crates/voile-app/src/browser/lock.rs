use iced::Task;

use super::mode::Mode;
use super::tab::TabId;
use super::{Browser, Message};
use crate::editor;
use crate::i18n::Phrase;

pub(super) const LOCKED: &str = "此分頁已鎖定編輯（Ctrl+E 解除）";
pub(super) const UNLOCKED: &str = "已解除鎖定，點區塊即可編輯";

impl Browser {
    pub(super) fn toggle_lock(&mut self, id: TabId) -> Task<Message> {
        let locked = self.tab(id).is_some_and(|tab| tab.mode == Mode::Locked);
        self.request_mode(id, if locked { Mode::Edit } else { Mode::Locked })
    }

    pub(super) fn refuses_edit(&mut self, id: TabId, message: &editor::Message) -> bool {
        if self.waits_for_twin(id, message) {
            return true;
        }
        let locked = self.tab(id).is_some_and(super::tab::Tab::is_locked);
        if !locked || matches!(message, editor::Message::Close | editor::Message::Retext(_)) {
            return false;
        }
        if matches!(
            message,
            editor::Message::Open { .. }
                | editor::Message::OpenEmpty
                | editor::Message::Undo
                | editor::Message::Redo
                | editor::Message::ToggleTask { .. }
                | editor::Message::TogglePrivate
        ) {
            self.status = Some(Phrase::pending(LOCKED));
        }
        true
    }

    pub(super) fn active_locked(&self) -> bool {
        self.active_tab().is_some_and(super::tab::Tab::is_locked)
    }
}
