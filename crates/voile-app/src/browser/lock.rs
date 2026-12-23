use iced::widget::{Space, button, container, row, text, tooltip};
use iced::{Center, Element, Left, Right, Task};

use super::tab::{Tab, TabId};
use super::view::hint;
use super::{Browser, Message};
use crate::editor;
use crate::theme;

pub(super) const LOCKED: &str = "此分頁已鎖定編輯（Ctrl+E 解除）";
const UNLOCKED: &str = "已解除鎖定，點區塊即可編輯";
const LABEL: &str = "鎖定編輯";
const KNOB: f32 = 12.0;
const TRACK_WIDTH: f32 = 30.0;

impl Browser {
    pub(super) fn toggle_lock(&mut self, id: TabId) -> Task<Message> {
        let active = self.active == Some(id);
        let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id && tab.is_document())
        else {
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
        let title = tab.title();
        self.status = Some(match (active, locked) {
            (true, true) => LOCKED.to_owned(),
            (true, false) => UNLOCKED.to_owned(),
            (false, true) => format!("已鎖定分頁「{title}」的編輯"),
            (false, false) => format!("已解除分頁「{title}」的鎖定"),
        });
        task
    }

    pub(super) fn refuses_edit(&mut self, id: TabId, message: &editor::Message) -> bool {
        if self.waits_for_twin(id, message) {
            return true;
        }
        let locked = self
            .tab(id)
            .is_some_and(|tab| tab.locked && tab.is_document());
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
            self.status = Some(LOCKED.to_owned());
        }
        true
    }

    pub(super) fn lock_switch(tab: &Tab) -> Element<'_, Message> {
        let locked = tab.locked;
        let tip = if locked {
            "已鎖定：點區塊不會進入編輯。按一下或 Ctrl+E 解除鎖定"
        } else {
            "鎖定這個分頁，點區塊不會進入編輯（Ctrl+E）"
        };
        let knob = container(Space::new().width(KNOB).height(KNOB))
            .style(move |theme| theme::style::switch_knob(theme, locked));
        let track = container(knob)
            .padding(2)
            .width(TRACK_WIDTH)
            .align_x(if locked { Right } else { Left })
            .style(move |theme| theme::style::switch_track(theme, locked));
        let content = row![track, text(LABEL).size(13)].spacing(8).align_y(Center);
        let switch = button(content)
            .on_press(Message::ToggleLock)
            .padding([4, 10])
            .style(move |theme, status| theme::style::lock_switch(theme, status, locked));
        tooltip(switch, hint(tip), tooltip::Position::Left).into()
    }

    pub(super) fn active_locked(&self) -> bool {
        self.active_tab()
            .is_some_and(|tab| tab.locked && tab.is_document())
    }
}
