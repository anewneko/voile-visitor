use iced::widget::text::{IntoFragment, LineHeight, Text};
use iced::widget::{container, row, text};
use iced::{Center, Element, Font, Pixels, border};

use super::icon::{Icon, glyph};
use super::paint::{Kind, button_style};
use crate::render::{ui_bold_font, ui_font};

pub(crate) type Button<'a, M> = iced::widget::Button<'a, M>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Metrics {
    pub(super) padding: [f32; 2],
    pub(super) size: f32,
    pub(super) line: f32,
    pub(super) gap: f32,
    pub(super) radius: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Large,
    Medium,
    Small,
    Chip,
    Menu,
    Tree,
    Nav,
}

impl Shape {
    pub(super) const fn metrics(self) -> Metrics {
        let (padding, [size, line], gap, radius) = match self {
            Self::Large => ([8.0, 18.0], [16.0, 20.0], 8.0, [3.0, 12.0, 3.0, 3.0]),
            Self::Medium => ([6.0, 14.0], [14.0, 18.0], 8.0, [3.0, 10.0, 3.0, 3.0]),
            Self::Small => ([4.0, 10.0], [13.0, 16.0], 6.0, [2.0, 8.0, 2.0, 2.0]),
            Self::Chip => ([4.0, 8.0], [13.0, 16.0], 4.0, [2.0, 8.0, 2.0, 2.0]),
            Self::Menu => ([5.0, 10.0], [14.0, 18.0], 8.0, [2.0, 8.0, 2.0, 2.0]),
            Self::Tree => ([4.0, 4.0], [13.0, 16.0], 6.0, [2.0, 8.0, 2.0, 2.0]),
            Self::Nav => ([6.0, 12.0], [14.0, 18.0], 8.0, [3.0, 10.0, 3.0, 3.0]),
        };
        Metrics {
            padding,
            size,
            line,
            gap,
            radius,
        }
    }

    pub(crate) const fn gap(self) -> f32 {
        self.metrics().gap
    }

    pub(crate) fn radius(self) -> border::Radius {
        corners(self.metrics().radius)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IconShape {
    Medium,
    Small,
    Mini,
}

impl IconShape {
    pub(super) const fn metrics(self) -> (f32, [f32; 4]) {
        match self {
            Self::Medium => (7.0, [3.0, 10.0, 3.0, 3.0]),
            Self::Small => (4.0, [2.0, 8.0, 2.0, 2.0]),
            Self::Mini => (2.0, [2.0, 6.0, 2.0, 2.0]),
        }
    }
}

pub(super) fn corners([left, right, bottom_right, bottom_left]: [f32; 4]) -> border::Radius {
    border::top_left(left)
        .top_right(right)
        .bottom_right(bottom_right)
        .bottom_left(bottom_left)
}

fn font(kind: Kind) -> Font {
    if kind.is_chosen() {
        ui_bold_font()
    } else {
        ui_font()
    }
}

pub(crate) fn label<'a>(content: impl IntoFragment<'a>, shape: Shape) -> Text<'a> {
    let Metrics { size, line, .. } = shape.metrics();
    text(content)
        .size(size)
        .line_height(LineHeight::Absolute(Pixels(line)))
}

pub(crate) fn button<'a, M: 'a>(
    content: impl IntoFragment<'a>,
    shape: Shape,
    kind: Kind,
) -> Button<'a, M> {
    shaped(label(content, shape).font(font(kind)), shape, kind)
}

pub(crate) fn button_with<'a, M: 'a>(
    icon: Icon,
    content: impl IntoFragment<'a>,
    shape: Shape,
    kind: Kind,
) -> Button<'a, M> {
    let label = label(content, shape).font(font(kind));
    let content = row![glyph(icon), label]
        .spacing(shape.gap())
        .align_y(Center);
    shaped(content, shape, kind)
}

pub(crate) fn shaped<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    shape: Shape,
    kind: Kind,
) -> Button<'a, M> {
    let radius = shape.radius();
    iced::widget::button(content)
        .padding(shape.metrics().padding)
        .style(move |theme, status| button_style(theme, kind, status, radius))
}

pub(crate) fn icon_button<'a, M: 'a>(icon: Icon, shape: IconShape, kind: Kind) -> Button<'a, M> {
    let (padding, radius) = shape.metrics();
    iced::widget::button(glyph(icon))
        .padding(padding)
        .style(move |theme, status| button_style(theme, kind, status, corners(radius)))
}

pub(crate) fn removable_chip<'a, M: 'a>(
    content: impl IntoFragment<'a>,
    chosen: bool,
) -> Button<'a, M> {
    let kind = Kind::chosen(chosen);
    let name = label(content, Shape::Chip).font(font(kind));
    let content = row![name, glyph(Icon::Close)]
        .spacing(Shape::Chip.gap())
        .align_y(Center);
    shaped(content, Shape::Chip, kind)
}

const CHIP_INSET: f32 = 2.0;

pub(crate) fn chip_name<'a, M: 'a>(content: impl IntoFragment<'a>) -> Button<'a, M> {
    let Metrics { padding, .. } = Shape::Chip.metrics();
    iced::widget::button(label(content, Shape::Chip))
        .padding(padding.map(|side| side - CHIP_INSET))
        .style(|theme, status| button_style(theme, Kind::Text, status, border::radius(CHIP_INSET)))
}

pub(crate) fn chip_frame<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    enabled: bool,
) -> Element<'a, M> {
    let status = if enabled {
        iced::widget::button::Status::Active
    } else {
        iced::widget::button::Status::Disabled
    };
    container(content)
        .padding(CHIP_INSET)
        .style(move |theme| {
            let style = button_style(theme, Kind::Secondary, status, Shape::Chip.radius());
            container::Style {
                background: style.background,
                text_color: Some(style.text_color),
                border: style.border,
                ..container::Style::default()
            }
        })
        .into()
}
