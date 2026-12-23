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

pub(crate) struct Panel<'a, M> {
    pub(super) element: Element<'a, M>,
    pub(super) actions: Vec<Option<M>>,
    pub(super) highlight: Option<usize>,
    pub(super) on_highlight: fn(usize) -> M,
}

pub(super) fn actions<M: Clone>(entries: &[Entry<M>]) -> Vec<Option<M>> {
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Item { action, .. } => action.clone(),
            Entry::Separator => None,
        })
        .collect()
}

pub(crate) fn panel<'a, M: Clone + 'a>(
    entries: Vec<Entry<M>>,
    highlight: Option<usize>,
    on_highlight: fn(usize) -> M,
) -> Panel<'a, M> {
    let actions = actions(&entries);
    let rows = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            Entry::Item {
                label,
                keys,
                action,
            } => item(label, keys, action, highlight == Some(index)),
            Entry::Separator => separator(),
        });
    let element = container(Column::with_children(rows).spacing(1).width(WIDTH))
        .padding(4)
        .style(theme::style::menu)
        .into();
    Panel {
        element,
        actions,
        highlight,
        on_highlight,
    }
}

fn item<'a, M: Clone + 'a>(
    label: String,
    keys: Option<&'static str>,
    action: Option<M>,
    highlighted: bool,
) -> Element<'a, M> {
    let enabled = action.is_some();
    let highlighted = highlighted && enabled;
    let keys = text(keys.unwrap_or_default())
        .size(KEY_SIZE)
        .style(move |theme: &Theme| key_style(theme, enabled, highlighted));
    let content = row![text(label).size(TEXT_SIZE).width(Fill), keys]
        .spacing(16)
        .align_y(Center);
    button(content)
        .on_press_maybe(action)
        .width(Fill)
        .padding([5, 10])
        .style(move |theme, status| item_style(theme, status, highlighted))
        .into()
}

fn separator<'a, M: 'a>() -> Element<'a, M> {
    let line = container(column![])
        .width(Fill)
        .height(1)
        .style(theme::style::divider);
    container(line).padding([4, 6]).into()
}

pub(super) fn item_style(
    theme: &Theme,
    status: button::Status,
    highlighted: bool,
) -> button::Style {
    if highlighted {
        return theme::style::selected_row(theme, status);
    }
    let status = match status {
        button::Status::Disabled => status,
        _ => button::Status::Active,
    };
    theme::style::text_button(theme, status)
}

fn key_style(theme: &Theme, enabled: bool, highlighted: bool) -> text::Style {
    let scheme = theme::scheme(theme);
    let muted = scheme.muted;
    text::Style {
        color: Some(if highlighted {
            scheme.selection_text
        } else if enabled {
            muted
        } else {
            iced::Color {
                a: muted.a * 0.45,
                ..muted
            }
        }),
    }
}
