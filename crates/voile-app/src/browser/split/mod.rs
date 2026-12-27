mod divider;
mod focus;
mod stored;
mod twin;
mod view;

use std::sync::Arc;

use iced::Task;
use iced::widget::operation;
use voile_core::watch::Observation;

use super::mode::Mode;
use super::tab::{Restore, Tab, TabId};
use super::zoom::anchor_of;
use super::{Browser, Message};
use crate::editor::EDITOR_ID;
use crate::i18n::menu::TabMenuItem;
use crate::i18n::window::Notice;
use crate::render::PageLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Half {
    Left,
    Right,
}

impl Half {
    pub(super) fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Split {
    pub(super) other: TabId,
    pub(super) focus: Half,
    pub(super) ratio: f32,
}

pub(crate) type Layouts = Vec<(TabId, PageLayout)>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SplitMessage {
    Toggle,
    Switch,
    Collapse(TabId),
    Pressed(Half),
    Resized(f32),
    Measured(Change, Layouts),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Change {
    Begin(TabId),
    Replace(TabId),
    End { keep: TabId },
    Close(Vec<TabId>),
    Refresh(TabId, Arc<Observation>),
    Resize(f32),
    Mode(TabId, Mode),
    Zoom,
}

fn splitting(message: SplitMessage) -> Message {
    Message::Split(message)
}

impl Browser {
    pub(super) fn splitting(&mut self, message: SplitMessage) -> Task<Message> {
        match message {
            SplitMessage::Toggle => self.toggle_split(),
            SplitMessage::Switch => self.switch_half(),
            SplitMessage::Collapse(id) => match self.split_tabs() {
                Some(shown) => match shown.into_iter().find(|kept| *kept != id) {
                    Some(keep) => self.reflow(Change::End { keep }),
                    None => Task::none(),
                },
                None => Task::none(),
            },
            SplitMessage::Pressed(half) => self.focus_half(half),
            SplitMessage::Resized(ratio) => self.reflow(Change::Resize(ratio)),
            SplitMessage::Measured(change, layouts) => self.apply_change(change, &layouts),
        }
    }

    pub(super) fn split_tabs(&self) -> Option<[TabId; 2]> {
        let split = self.split?;
        let active = self.active?;
        Some(match split.focus {
            Half::Left => [active, split.other],
            Half::Right => [split.other, active],
        })
    }

    pub(super) fn shown_tabs(&self) -> Vec<TabId> {
        let other = self.split.map(|split| split.other);
        self.active.into_iter().chain(other).collect()
    }

    pub(super) fn is_shown(&self, id: TabId) -> bool {
        self.shown_tabs().contains(&id)
    }

    pub(super) fn shows_document(&self) -> bool {
        self.shown_tabs()
            .into_iter()
            .filter_map(|id| self.tab(id))
            .any(|tab| tab.content.loaded().is_some())
    }

    pub(super) fn measure_shown(&self) -> Task<Layouts> {
        let measures = self.shown_tabs().into_iter().filter_map(|id| {
            let loaded = self.tab(id)?.content.loaded()?;
            Some(loaded.page.measure().map(move |layout| (id, layout)))
        });
        Task::batch(measures).collect()
    }

    pub(super) fn hold_places(&self, layouts: &[(TabId, PageLayout)]) -> Task<Message> {
        Task::batch(layouts.iter().filter_map(|(id, layout)| {
            let loaded = self
                .tab(*id)
                .filter(|_| self.is_shown(*id))?
                .content
                .loaded()?;
            let (block, fraction) = anchor_of(layout)?;
            Some(loaded.page.scroll_within_block(block, fraction))
        }))
    }

    pub(super) fn beside_label(&self) -> TabMenuItem {
        match self.split.map(|split| split.focus) {
            None | Some(Half::Left) => TabMenuItem::BesideRight,
            Some(Half::Right) => TabMenuItem::BesideLeft,
        }
    }

    fn toggle_split(&mut self) -> Task<Message> {
        let Some(active) = self.active else {
            return Task::none();
        };
        if self.split.is_some() {
            return self.reflow(Change::End { keep: active });
        }
        if let Some(right) = self.companion(active) {
            return self.reflow(Change::Begin(right));
        }
        let right = self.new_tab_id();
        let serial = self.new_serial();
        self.tabs.push(Tab::blank(right, serial));
        self.reflow(Change::Begin(right))
    }

    fn companion(&self, active: TabId) -> Option<TabId> {
        let seen = self
            .previous
            .filter(|&id| id != active && self.tab_index(id).is_some());
        seen.or_else(|| {
            let at = self.tab_index(active)?;
            let right = self.tabs.get(at + 1);
            let left = at.checked_sub(1).and_then(|left| self.tabs.get(left));
            right.or(left).map(|tab| tab.id)
        })
    }

    pub(super) fn show_beside(&mut self, id: TabId) -> Task<Message> {
        if self.is_shown(id) || self.tab_index(id).is_none() {
            return Task::none();
        }
        self.reflow(if self.split.is_some() {
            Change::Replace(id)
        } else {
            Change::Begin(id)
        })
    }

    pub(super) fn surviving_half(&self, closing: &[TabId]) -> Option<TabId> {
        match self.split_tabs()?.map(|id| (id, closing.contains(&id))) {
            [(id, false), (_, true)] | [(_, true), (id, false)] => Some(id),
            _ => None,
        }
    }

    pub(super) fn shows_blank(&self) -> bool {
        self.shown_tabs()
            .into_iter()
            .filter_map(|id| self.tab(id))
            .any(Tab::is_blank)
    }

    pub(super) fn reflow(&self, change: Change) -> Task<Message> {
        self.measure_shown()
            .map(move |layouts| splitting(SplitMessage::Measured(change.clone(), layouts)))
    }

    fn apply_change(&mut self, change: Change, layouts: &[(TabId, PageLayout)]) -> Task<Message> {
        if change != Change::Zoom {
            for (id, layout) in layouts {
                self.remember(*id, Some(layout));
            }
        }
        match change {
            Change::Zoom => self.apply_zoom(layouts),
            Change::Begin(right) => self.begin_split(right, layouts),
            Change::Replace(id) => self.replace_other(id),
            Change::End { keep } => self.end_split(keep, layouts),
            Change::Close(closing) => {
                let held = match self.surviving_half(&closing) {
                    Some(keep) => self.end_split(keep, layouts),
                    None => Task::none(),
                };
                Task::batch([held, self.drop_tabs(&closing)])
            }
            Change::Mode(id, mode) => {
                let seen = layouts.iter().find(|(tab, _)| *tab == id);
                self.apply_mode(id, mode, seen.map(|(_, layout)| layout))
            }
            Change::Refresh(id, written) => self.refresh_twin(id, &written, layouts),
            Change::Resize(ratio) => {
                if let Some(split) = &mut self.split {
                    split.ratio = ratio;
                }
                self.hold_places(layouts)
            }
        }
    }

    fn begin_split(&mut self, right: TabId, layouts: &[(TabId, PageLayout)]) -> Task<Message> {
        let Some(left) = self
            .active
            .filter(|&left| left != right && self.split.is_none())
        else {
            return Task::none();
        };
        if self.tab_index(right).is_none() {
            return Task::none();
        }
        self.active = Some(right);
        self.split = Some(Split {
            other: left,
            focus: Half::Right,
            ratio: divider::EVEN,
        });
        let shown = self.show_active(true);
        let focused = if self.active_is_blank() {
            operation::focus(Self::address_id())
        } else {
            self.focus_editor()
        };
        Task::batch([shown, self.hold_places(layouts)]).chain(focused)
    }

    fn replace_other(&mut self, id: TabId) -> Task<Message> {
        let gone = self.tab_index(id).is_none() || self.is_shown(id);
        let Some(split) = self.split.as_mut().filter(|_| !gone) else {
            return Task::none();
        };
        self.previous = Some(split.other);
        split.other = id;
        let serial = self.new_serial();
        if let Some(tab) = self.tab_mut(id) {
            tab.serial = serial;
        }
        self.restore_tab(id)
    }

    fn end_split(&mut self, keep: TabId, layouts: &[(TabId, PageLayout)]) -> Task<Message> {
        let Some(hidden) = self
            .split_tabs()
            .filter(|shown| shown.contains(&keep))
            .and_then(|shown| shown.into_iter().find(|id| *id != keep))
        else {
            return Task::none();
        };
        self.split = None;
        self.active = Some(keep);
        self.previous = Some(hidden);
        self.sync_address();
        self.hold_places(layouts).chain(self.focus_editor())
    }

    pub(super) fn restore_tab(&mut self, id: TabId) -> Task<Message> {
        if self.tab(id).is_some_and(Tab::is_blank) {
            self.refresh_waiting_drafts();
        }
        match self.tab(id).map(Tab::restore) {
            Some(Restore::Scrolled(task)) => task,
            Some(Restore::MissingAnchor(anchor)) => {
                self.status = Some(Notice::NoHeading { anchor }.into());
                Task::none()
            }
            Some(Restore::Nothing) | None => Task::none(),
        }
    }

    pub(super) fn refresh_shown(&mut self, id: TabId) -> Task<Message> {
        if self.active == Some(id) {
            self.show_active(false)
        } else if self.is_shown(id) {
            self.restore_tab(id)
        } else {
            Task::none()
        }
    }

    pub(super) fn sync_address(&mut self) {
        self.address = self.active_tab().map_or_else(String::new, Tab::address);
    }

    pub(super) fn focus_editor(&self) -> Task<Message> {
        let editing = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.editor.is_editing());
        if editing {
            operation::focus(EDITOR_ID)
        } else {
            Task::none()
        }
    }
}
