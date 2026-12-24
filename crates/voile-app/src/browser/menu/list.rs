use iced::widget::button::{Status, Style};
use iced::widget::text::IntoFragment;
use iced::widget::{Column, column, container, row, text};
use iced::{Center, Color, Element, Fill, Theme};

use crate::theme::{self, Icon, Kind, Shape, glyph};

const WIDTH: f32 = 248.0;
const KEY_SIZE: f32 = 12.0;

pub(crate) enum Entry<M> {
    Item {
        icon: Option<Icon>,
        label: String,
        keys: Option<&'static str>,
        action: Option<M>,
    },
    Separator,
}

impl<M> Entry<M> {
    pub(crate) fn item<'a>(
        label: impl IntoFragment<'a>,
        keys: Option<&'static str>,
        action: Option<M>,
    ) -> Self {
        Self::Item {
            icon: None,
            label: label.into_fragment().into_owned(),
            keys,
            action,
        }
    }

    pub(crate) fn with_icon(self, icon: Icon) -> Self {
        match self {
            Self::Item {
                label,
                keys,
                action,
                ..
            } => Self::Item {
                icon: Some(icon),
                label,
                keys,
                action,
            },
            Self::Separator => Self::Separator,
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
                icon,
                label,
                keys,
                action,
            } => item(icon, label, keys, action, highlight == Some(index)),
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
    icon: Option<Icon>,
    label: String,
    keys: Option<&'static str>,
    action: Option<M>,
    highlighted: bool,
) -> Element<'a, M> {
    let enabled = action.is_some();
    let highlighted = highlighted && enabled;
    let keys = text(keys.unwrap_or_default())
        .size(KEY_SIZE)
        .style(move |theme: &Theme| text::Style {
            color: Some(faint(theme, enabled)),
        });
    let mut name = row![].spacing(Shape::Menu.gap()).align_y(Center);
    if let Some(icon) = icon {
        name = name.push(glyph(icon).tint(move |theme| {
            if highlighted {
                theme::scheme(theme).text
            } else {
                faint(theme, enabled)
            }
        }));
    }
    let name = name.push(theme::label(label, Shape::Menu).width(Fill));
    let content = row![name.width(Fill), keys].spacing(16).align_y(Center);
    theme::shaped(content, Shape::Menu, Kind::Text)
        .on_press_maybe(action)
        .width(Fill)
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

pub(super) fn item_style(theme: &Theme, status: Status, highlighted: bool) -> Style {
    let status = match (status, highlighted) {
        (Status::Disabled | Status::Pressed, true) | (Status::Disabled, false) => status,
        (_, true) => Status::Hovered,
        (_, false) => Status::Active,
    };
    theme::button_style(theme, Kind::Text, status, Shape::Menu.radius())
}

fn faint(theme: &Theme, enabled: bool) -> Color {
    let muted = theme::scheme(theme).muted;
    if enabled {
        muted
    } else {
        muted.scale_alpha(theme::DISABLED_ALPHA)
    }
}
