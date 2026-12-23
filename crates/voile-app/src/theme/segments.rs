use iced::widget::button::Status;
use iced::widget::{Row, Space, column, container, row, stack};
use iced::{Border, Bottom, Center, Color, Element, Fill, Theme, border};

use super::button::{Shape, corners, label};
use super::paint::{Kind, button_style, paint};
use super::scheme;
use super::switch::{KNOB, KNOB_RADIUS};
use crate::render::{ui_bold_font, ui_font};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    Joined,
    Marked,
}

const BAR: f32 = 2.0;
const RADIUS: [f32; 4] = [2.0, 8.0, 2.0, 2.0];

fn frame(theme: &Theme) -> container::Style {
    let paint = paint(scheme(theme).dark, Kind::LockOff, Status::Active);
    container::Style {
        background: paint.background.map(Into::into),
        border: Border {
            color: paint.border.unwrap_or(Color::TRANSPARENT),
            width: 1.0,
            radius: corners(RADIUS),
        },
        ..container::Style::default()
    }
}

fn accent(theme: &Theme) -> Color {
    let paint = paint(scheme(theme).dark, Kind::Selected, Status::Active);
    paint.border.unwrap_or(Color::TRANSPARENT)
}

fn edge(theme: &Theme) -> Color {
    let paint = paint(scheme(theme).dark, Kind::Secondary, Status::Active);
    paint.border.unwrap_or(Color::TRANSPARENT)
}

fn knob<'a, M: 'a>(chosen: bool) -> Element<'a, M> {
    container(Space::new().width(KNOB).height(KNOB))
        .style(move |theme| {
            let color = if chosen { accent(theme) } else { edge(theme) };
            let style = container::Style::default().border(Border {
                color,
                width: 1.0,
                radius: corners(KNOB_RADIUS),
            });
            if chosen {
                style.background(color)
            } else {
                style
            }
        })
        .into()
}

pub(crate) fn segments<'a, M: Clone + 'a, const N: usize>(
    options: [(&'a str, M); N],
    chosen: usize,
    look: Look,
) -> Element<'a, M> {
    let mut parts = Row::new();
    for (index, (name, message)) in options.into_iter().enumerate() {
        let on = index == chosen;
        let font = if on { ui_bold_font() } else { ui_font() };
        let text = label(name, Shape::Small).font(font);
        let left = if index == 0 { RADIUS[0] } else { 0.0 };
        let right = if index + 1 == N { RADIUS[1] } else { 0.0 };
        let low = if index + 1 == N { RADIUS[2] } else { 0.0 };
        let radius = corners([left, right, low, left]);
        let kind = if on { Kind::Selected } else { Kind::Text };
        let content: Element<'a, M> = match look {
            Look::Joined => text.into(),
            Look::Marked => row![knob(on), text].spacing(6).align_y(Center).into(),
        };
        let button = iced::widget::button(content)
            .padding([4, 10])
            .on_press(message)
            .style(move |theme, status| {
                let mut style = button_style(theme, kind, status, radius);
                if !on && status == Status::Hovered {
                    let paint = paint(scheme(theme).dark, Kind::Secondary, status);
                    style.border.color = paint.border.unwrap_or(Color::TRANSPARENT);
                    style.border.width = 1.0;
                }
                style
            });
        let part: Element<'a, M> = if on && look == Look::Joined {
            let bar = container(Space::new().width(Fill).height(BAR)).style(|theme| {
                container::Style::default()
                    .background(accent(theme))
                    .border(border::rounded(1))
            });
            let bar = container(column![bar]).padding([1, 6]).align_y(Bottom);
            stack![button, bar.width(Fill).height(Fill)].into()
        } else {
            button.into()
        };
        if index > 0 {
            let line = Space::new().width(1).height(24);
            parts = parts.push(
                container(line).style(|theme| container::Style::default().background(edge(theme))),
            );
        }
        parts = parts.push(part);
    }
    container(parts).style(frame).into()
}
