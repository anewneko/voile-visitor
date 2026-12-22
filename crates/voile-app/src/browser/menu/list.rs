use iced::widget::{Column, button, column, container, row, text};
use iced::{Center, Element, Fill, Theme};

use crate::theme;

const WIDTH: f32 = 248.0;
const TEXT_SIZE: f32 = 14.0;
const KEY_SIZE: f32 = 12.0;

pub(crate) enum Entry<M> {
    Item {
        label: String,
        keys: Option<&'static str>,
        action: Option<M>,
    },
    Separator,
}

impl<M> Entry<M> {
    pub(crate) fn item(
        label: impl Into<String>,
        keys: Option<&'static str>,
        action: Option<M>,
    ) -> Self {
        Self::Item {
            label: label.into(),
            keys,
            action,
        }
    }
}

pub(crate) fn panel<'a, M: Clone + 'a>(entries: Vec<Entry<M>>) -> Element<'a, M> {
    let rows = entries.into_iter().map(|entry| match entry {
        Entry::Item {
            label,
            keys,
            action,
        } => item(label, keys, action),
        Entry::Separator => separator(),
    });
    container(Column::with_children(rows).spacing(1).width(WIDTH))
        .padding(4)
        .style(theme::style::menu)
        .into()
}

fn item<'a, M: Clone + 'a>(
    label: String,
    keys: Option<&'static str>,
    action: Option<M>,
) -> Element<'a, M> {
    let enabled = action.is_some();
    let keys = text(keys.unwrap_or_default())
        .size(KEY_SIZE)
        .style(move |theme: &Theme| key_style(theme, enabled));
    let content = row![text(label).size(TEXT_SIZE).width(Fill), keys]
        .spacing(16)
        .align_y(Center);
    button(content)
        .on_press_maybe(action)
        .width(Fill)
        .padding([5, 10])
        .style(theme::style::text_button)
        .into()
}

fn separator<'a, M: 'a>() -> Element<'a, M> {
    let line = container(column![])
        .width(Fill)
        .height(1)
        .style(theme::style::divider);
    container(line).padding([4, 6]).into()
}

fn key_style(theme: &Theme, enabled: bool) -> text::Style {
    let muted = theme::scheme(theme).muted;
    text::Style {
        color: Some(if enabled {
            muted
        } else {
            iced::Color {
                a: muted.a * 0.45,
                ..muted
            }
        }),
    }
}
