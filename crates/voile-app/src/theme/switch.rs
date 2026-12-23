use std::cell::Cell;
use std::rc::Rc;

use iced::widget::button::Status;
use iced::widget::text::IntoFragment;
use iced::widget::{Space, container, row};
use iced::{Center, Color, Left, Right, Theme, border, color};

use super::button::{Button, Shape, corners, label};
use super::paint::{Kind, button_style, paint};
use super::scheme;

const GAP: f32 = 8.0;
pub(super) const TRACK: [f32; 2] = [30.0, 16.0];
pub(super) const TRACK_PADDING: f32 = 2.0;
pub(super) const TRACK_RADIUS: [f32; 4] = [2.0, 5.0, 2.0, 2.0];
pub(super) const KNOB: f32 = 12.0;
pub(super) const KNOB_RADIUS: [f32; 4] = [1.0, 4.0, 1.0, 1.0];

pub(super) fn colors(dark: bool, on: bool, status: Status) -> (Color, Color) {
    let kind = if on { Kind::LockOn } else { Kind::LockOff };
    let base = if dark && !on && status == Status::Pressed {
        Status::Active
    } else {
        status
    };
    let track = paint(dark, kind, base).border.unwrap_or(Color::TRANSPARENT);
    let knob = match (dark, on) {
        (true, true) => color!(0x24_1b_2b),
        (true, false) => color!(0x2e_24_35),
        (false, _) => color!(0xfb_f7_ee),
    };
    (track, knob)
}

fn filled(color: Color, radius: border::Radius) -> container::Style {
    container::Style::default()
        .background(color)
        .border(border::rounded(radius))
}

pub(crate) fn switch<'a, M: 'a>(content: impl IntoFragment<'a>, on: bool) -> Button<'a, M> {
    let kind = if on { Kind::LockOn } else { Kind::LockOff };
    let status = Rc::new(Cell::new(Status::Active));
    let [knob_status, track_status] = [status.clone(), status.clone()];
    let look =
        move |theme: &Theme, status: &Cell<Status>| colors(scheme(theme).dark, on, status.get());
    let knob = container(Space::new().width(KNOB).height(KNOB))
        .style(move |theme| filled(look(theme, &knob_status).1, corners(KNOB_RADIUS)));
    let track = container(knob)
        .padding(TRACK_PADDING)
        .width(TRACK[0])
        .align_x(if on { Right } else { Left })
        .style(move |theme| filled(look(theme, &track_status).0, corners(TRACK_RADIUS)));
    let content = row![track, label(content, Shape::Small)]
        .spacing(GAP)
        .align_y(Center);
    let radius = Shape::Small.radius();
    super::button::shaped(content, Shape::Small, kind).style(move |theme, now| {
        status.set(now);
        button_style(theme, kind, now, radius)
    })
}
