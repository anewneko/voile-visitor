mod keys;
mod wheel;

use iced::widget::{button, text, tooltip};
use iced::{Element, Task};
use voile_core::link::History;

use super::view::hint;
use super::{Browser, Message};
use crate::render::{PageLayout, Zoom};
use crate::theme;

pub(super) use keys::key;
pub(super) use wheel::wheel;

const INDICATOR_SIZE: f32 = 13.0;
const INDICATOR_TIP: &str = "閱讀區的字級（Ctrl+＝ 放大、Ctrl+－ 縮小）；按一下回到 100%";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ZoomMessage {
    Larger,
    Smaller,
    Reset,
    Measured(Option<(usize, f32)>),
}

#[derive(Debug, Default)]
pub(super) struct Zooming {
    pub(super) current: Zoom,
    target: Option<Zoom>,
}

impl Zooming {
    pub(super) fn restore(percent: Option<u16>) -> Self {
        Self {
            current: percent.map_or(Zoom::DEFAULT, Zoom::from_percent),
            target: None,
        }
    }

    pub(super) fn stored(&self) -> Option<u16> {
        (!self.current.is_default()).then_some(self.current.percent())
    }
}

impl Browser {
    pub(super) fn zoom(&mut self, message: ZoomMessage) -> Task<Message> {
        match message {
            ZoomMessage::Larger => self.request_zoom(Zoom::larger),
            ZoomMessage::Smaller => self.request_zoom(Zoom::smaller),
            ZoomMessage::Reset => self.request_zoom(|_| Zoom::DEFAULT),
            ZoomMessage::Measured(anchor) => self.apply_zoom(anchor),
        }
    }

    pub(super) fn zoom_level(&self) -> Zoom {
        self.zooming.current
    }

    fn request_zoom(&mut self, change: impl FnOnce(Zoom) -> Zoom) -> Task<Message> {
        let waiting = self.zooming.target.is_some();
        let base = self.zooming.target.unwrap_or(self.zooming.current);
        let target = change(base);
        if target == base {
            return Task::none();
        }
        self.zooming.target = Some(target);
        if waiting {
            return Task::none();
        }
        let Some(loaded) = self.active_tab().and_then(|tab| tab.content.loaded()) else {
            return self.apply_zoom(None);
        };
        loaded.page.measure().collect().map(|layouts| {
            let anchor = layouts.first().and_then(anchor_of);
            Message::Zoom(ZoomMessage::Measured(anchor))
        })
    }

    fn apply_zoom(&mut self, anchor: Option<(usize, f32)>) -> Task<Message> {
        let Some(target) = self.zooming.target.take() else {
            return Task::none();
        };
        let ratio = target.factor() / self.zooming.current.factor();
        self.zooming.current = target;
        for tab in &mut self.tabs {
            if let Some(history) = rescaled(&tab.history, ratio) {
                tab.history = history;
            }
        }
        let Some((block, fraction)) = anchor else {
            return Task::none();
        };
        self.active_tab()
            .and_then(|tab| tab.content.loaded())
            .map_or_else(Task::none, |loaded| {
                loaded.page.scroll_within_block(block, fraction)
            })
    }

    pub(super) fn zoom_indicator(&self) -> Option<Element<'_, Message>> {
        let zoom = self.zooming.current;
        if zoom.is_default() {
            return None;
        }
        let label = button(text(zoom.label()).size(INDICATOR_SIZE))
            .on_press(Message::Zoom(ZoomMessage::Reset))
            .padding([0, 6])
            .style(theme::style::text_button);
        Some(tooltip(label, hint(INDICATOR_TIP), tooltip::Position::Top).into())
    }
}

fn anchor_of(layout: &PageLayout) -> Option<(usize, f32)> {
    let (block, within) = layout.top_block()?;
    let height = layout.blocks.get(block)?.height;
    let fraction = if height > 0.0 { within / height } else { 0.0 };
    Some((block, fraction.clamp(0.0, 1.0)))
}

fn rescaled(history: &History, ratio: f32) -> Option<History> {
    if history
        .entries()
        .iter()
        .all(|entry| entry.position.is_none())
    {
        return None;
    }
    let entries = history
        .entries()
        .iter()
        .cloned()
        .map(|mut entry| {
            if let Some(position) = &mut entry.position {
                position.within *= ratio;
            }
            entry
        })
        .collect();
    History::from_parts(entries, history.current_index()).ok()
}
