use iced::widget::button::Status;
use iced::widget::text::IntoFragment;
use iced::widget::{Row, Space, column, container, stack};
use iced::{Border, Bottom, Color, Element, Fill, Theme, border};

use super::button::{Shape, corners, label};
use super::paint::{Kind, button_style, paint};
use super::scheme;
use crate::render::{ui_bold_font, ui_font};

pub(super) const HEIGHT: f32 = 24.0;
pub(super) const PADDING: [u16; 2] = [4, 10];
pub(super) const RADIUS: [f32; 4] = [2.0, 8.0, 2.0, 2.0];
pub(super) const DIVIDER: f32 = 1.0;
pub(super) const UNDERLINE: f32 = 2.0;
pub(super) const UNDERLINE_INSET: [u16; 2] = [1, 6];
pub(super) const UNDERLINE_RADIUS: f32 = 1.0;
pub(super) const FRAME: Kind = Kind::Secondary;
pub(super) const CHOSEN: Kind = Kind::Selected;
pub(super) const OTHER: Kind = Kind::Text;

fn edge(theme: &Theme, kind: Kind, status: Status) -> Color {
    paint(scheme(theme).dark, kind, status)
        .border
        .unwrap_or(Color::TRANSPARENT)
}

fn frame(theme: &Theme) -> container::Style {
    container::Style {
        background: paint(scheme(theme).dark, FRAME, Status::Active)
            .background
            .map(Into::into),
        border: Border {
            color: edge(theme, FRAME, Status::Active),
            width: 1.0,
            radius: corners(RADIUS),
        },
        ..container::Style::default()
    }
}

fn underline<'a, M: 'a>() -> Element<'a, M> {
    let bar = container(Space::new().width(Fill).height(UNDERLINE)).style(|theme| {
        container::Style::default()
            .background(edge(theme, CHOSEN, Status::Active))
            .border(border::rounded(UNDERLINE_RADIUS))
    });
    container(column![bar])
        .padding(UNDERLINE_INSET)
        .align_y(Bottom)
        .width(Fill)
        .height(Fill)
        .into()
}

fn divider<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new().width(DIVIDER).height(HEIGHT))
        .style(|theme| container::Style::default().background(edge(theme, FRAME, Status::Active)))
        .into()
}

pub(crate) fn segments<'a, M: Clone + 'a, const N: usize>(
    options: [(impl IntoFragment<'a>, M); N],
    chosen: usize,
    wrap: impl Fn(usize, Element<'a, M>) -> Element<'a, M>,
) -> Element<'a, M> {
    let mut parts = Row::new();
    for (index, (name, message)) in options.into_iter().enumerate() {
        let on = index == chosen;
        let font = if on { ui_bold_font() } else { ui_font() };
        let ends = |at: usize, corner: usize| if index == at { RADIUS[corner] } else { 0.0 };
        let radius = corners([ends(0, 0), ends(N - 1, 1), ends(N - 1, 2), ends(0, 3)]);
        let button = iced::widget::button(label(name, Shape::Small).font(font))
            .padding(PADDING)
            .on_press(message)
            .style(move |theme, status| {
                let kind = if on { CHOSEN } else { OTHER };
                let mut style = button_style(theme, kind, status, radius);
                if !on && status == Status::Hovered {
                    style.border.color = edge(theme, FRAME, status);
                    style.border.width = 1.0;
                }
                style
            });
        if index > 0 {
            parts = parts.push(divider());
        }
        parts = parts.push(wrap(
            index,
            if on {
                stack![button, underline()].into()
            } else {
                button.into()
            },
        ));
    }
    container(parts).style(frame).into()
}
