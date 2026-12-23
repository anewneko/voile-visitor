use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, text, tooltip};
use iced::{Center, Element, Fill, Theme};

use super::divider::split_view;
use super::{Half, Split, SplitMessage, splitting};
use crate::browser::tab::Tab;
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::theme;

const LABEL_SIZE: f32 = 13.0;
const COLLAPSE_HINT: &str = "收起這一邊，分頁留著";

impl Browser {
    pub(in crate::browser) fn reading_area(&self) -> Element<'_, Message> {
        let Some(active) = self.active_tab() else {
            return self.welcome();
        };
        let shown = self
            .split
            .and_then(|split| Some((split, self.tab(split.other)?)));
        match shown {
            Some((split, other)) => self.halves(split, active, other),
            None => self.reading(active, true),
        }
    }

    fn halves<'a>(&'a self, split: Split, active: &'a Tab, other: &'a Tab) -> Element<'a, Message> {
        let focused = self.half(active, true);
        let faded = self.half(other, false);
        let halves = match split.focus {
            Half::Left => [focused, faded],
            Half::Right => [faded, focused],
        };
        split_view(
            halves,
            split.focus,
            split.ratio,
            |half| splitting(SplitMessage::Pressed(half)),
            |ratio| splitting(SplitMessage::Resized(ratio)),
        )
        .into()
    }

    fn half<'a>(&'a self, tab: &'a Tab, focused: bool) -> Element<'a, Message> {
        let id = tab.id;
        let body: Element<'a, Message> =
            column![self.half_header(tab, focused), self.reading(tab, focused)].into();
        body.map(move |message| Message::On(id, Box::new(message)))
    }

    fn half_header<'a>(&self, tab: &'a Tab, focused: bool) -> Element<'a, Message> {
        let label = text(self.marked_label(tab))
            .size(LABEL_SIZE)
            .wrapping(Wrapping::None)
            .style(move |theme: &Theme| {
                if focused {
                    text::Style::default()
                } else {
                    faded_text(theme)
                }
            });
        let label = tooltip(
            container(label).width(Fill).clip(true),
            hint(tab.location()),
            tooltip::Position::Bottom,
        );
        let collapse = button(text("×").size(14))
            .on_press(splitting(SplitMessage::Collapse(tab.id)))
            .padding([0, 6])
            .style(theme::style::text_button);
        let collapse = tooltip(collapse, hint(COLLAPSE_HINT), tooltip::Position::Bottom);
        let accent = container(column![])
            .width(Fill)
            .height(2)
            .style(move |theme| theme::style::accent(theme, focused));
        let divider = container(column![])
            .width(Fill)
            .height(1)
            .style(theme::style::divider);
        let bar = row![label, collapse].spacing(4).align_y(Center);
        column![accent, container(bar).padding([3, 12]), divider].into()
    }
}
