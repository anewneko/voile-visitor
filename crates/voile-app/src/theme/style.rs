use iced::widget::{container, text, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector, border};

use super::scheme;

const RADIUS: f32 = 4.0;
const MARK_RADIUS: f32 = 3.0;
const FRAME_ALPHA: f32 = 0.5;
const LINE_ALPHA: f32 = 0.3;
const PANEL_RADIUS: border::Radius = border::Radius {
    top_left: 4.0,
    top_right: 14.0,
    bottom_right: 4.0,
    bottom_left: 4.0,
};

fn outline(color: Color) -> Border {
    Border {
        color,
        width: 1.0,
        radius: RADIUS.into(),
    }
}

pub(crate) fn input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let scheme = scheme(theme);
    let border = match status {
        text_input::Status::Hovered | text_input::Status::Focused { .. } => outline(scheme.muted),
        _ => outline(scheme.border),
    };
    text_input::Style {
        background: Background::Color(scheme.reading),
        border,
        icon: scheme.muted,
        placeholder: scheme.muted,
        value: scheme.text,
        selection: scheme.selection,
    }
}

pub(crate) fn window(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.window)
        .color(scheme.text)
}

pub(crate) fn reading(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.reading)
        .color(scheme.text)
}

pub(crate) fn tooltip(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.reading)
        .color(scheme.text)
        .border(outline(scheme.border))
}

pub(crate) fn card(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.reading)
        .color(scheme.text)
        .border(outline(scheme.border))
}

pub(crate) fn divider(theme: &Theme) -> container::Style {
    container::Style::default().background(scheme(theme).border)
}

pub(crate) fn group(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.window)
        .color(scheme.text)
        .border(outline(scheme.border.scale_alpha(FRAME_ALPHA)))
}

pub(crate) fn faint_divider(theme: &Theme) -> container::Style {
    container::Style::default().background(scheme(theme).border.scale_alpha(LINE_ALPHA))
}

pub(crate) fn muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(scheme(theme).muted),
    }
}

pub(crate) fn tab(theme: &Theme, active: bool) -> container::Style {
    let scheme = scheme(theme);
    let style = container::Style::default().border(border::rounded(border::top(RADIUS)));
    if active {
        style.background(scheme.reading).color(scheme.text)
    } else {
        style.color(scheme.muted)
    }
}

pub(crate) fn accent(theme: &Theme, active: bool) -> container::Style {
    let scheme = scheme(theme);
    if active {
        container::Style::default().background(scheme.focus)
    } else {
        container::Style::default()
    }
}

pub(crate) fn faint_accent(theme: &Theme) -> container::Style {
    container::Style::default().background(scheme(theme).border)
}

pub(crate) fn menu(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.reading)
        .color(scheme.text)
        .border(border::rounded(PANEL_RADIUS).color(scheme.border).width(1))
        .shadow(Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
            offset: Vector::new(0.0, 3.0),
            blur_radius: 10.0,
        })
}

pub(crate) fn dialog(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.reading)
        .color(scheme.text)
        .border(border::rounded(PANEL_RADIUS).color(scheme.border).width(1))
}

pub(crate) fn backdrop(_theme: &Theme) -> container::Style {
    container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.45))
}

pub(crate) fn card_dialog(theme: &Theme) -> container::Style {
    dialog(theme).shadow(Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
        offset: Vector::new(0.0, 4.0),
        blur_radius: 16.0,
    })
}

pub(crate) fn keycap(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.window)
        .color(scheme.text)
        .border(outline(scheme.muted))
}

pub(crate) fn mark(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .color(scheme.focus)
        .border(border::rounded(MARK_RADIUS).color(scheme.focus).width(1))
}

pub(crate) fn badge(theme: &Theme) -> container::Style {
    let scheme = scheme(theme);
    container::Style::default()
        .background(scheme.selection)
        .color(scheme.selection_text)
        .border(border::rounded(RADIUS))
}
