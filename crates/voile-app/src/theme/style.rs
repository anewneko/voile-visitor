use iced::widget::{button, container, text, text_input};
use iced::{Background, Border, Color, Theme, border};

use super::{Scheme, scheme};

const RADIUS: f32 = 4.0;
const DISABLED_ALPHA: f32 = 0.45;

fn outline(color: Color) -> Border {
    Border {
        color,
        width: 1.0,
        radius: RADIUS.into(),
    }
}

fn button_style(background: Option<Color>, text: Color, border: Border) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color: text,
        border,
        ..button::Style::default()
    }
}

fn disabled(style: &button::Style) -> button::Style {
    let fade = |color: Color| Color {
        a: color.a * DISABLED_ALPHA,
        ..color
    };
    button::Style {
        background: style
            .background
            .map(|background| background.scale_alpha(DISABLED_ALPHA)),
        text_color: fade(style.text_color),
        border: Border {
            color: fade(style.border.color),
            ..style.border
        },
        ..*style
    }
}

pub(crate) fn hover(scheme: &Scheme) -> Color {
    iced::theme::palette::mix(scheme.reading, scheme.selection, 0.6)
}

pub(crate) fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let scheme = scheme(theme);
    let base = button_style(
        Some(scheme.button),
        scheme.button_text,
        outline(scheme.border),
    );
    match status {
        button::Status::Active | button::Status::Pressed => base,
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(
                theme.extended_palette().primary.strong.color,
            )),
            ..base
        },
        button::Status::Disabled => disabled(&base),
    }
}

pub(crate) fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let scheme = scheme(theme);
    let base = button_style(Some(scheme.reading), scheme.text, outline(scheme.border));
    match status {
        button::Status::Active => base,
        button::Status::Hovered | button::Status::Pressed => button::Style {
            background: Some(Background::Color(hover(scheme))),
            ..base
        },
        button::Status::Disabled => disabled(&base),
    }
}

pub(crate) fn text_button(theme: &Theme, status: button::Status) -> button::Style {
    let scheme = scheme(theme);
    let base = button_style(None, scheme.text, Border::default().rounded(RADIUS));
    match status {
        button::Status::Active => base,
        button::Status::Hovered | button::Status::Pressed => button::Style {
            background: Some(Background::Color(hover(scheme))),
            ..base
        },
        button::Status::Disabled => disabled(&base),
    }
}

pub(crate) fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let scheme = scheme(theme);
    let base = button_style(Some(scheme.danger), scheme.window, outline(scheme.border));
    match status {
        button::Status::Disabled => disabled(&base),
        _ => base,
    }
}

pub(crate) fn selected_button(theme: &Theme, status: button::Status) -> button::Style {
    let scheme = scheme(theme);
    let base = button_style(
        Some(scheme.selection),
        scheme.selection_text,
        outline(scheme.focus),
    );
    match status {
        button::Status::Disabled => disabled(&base),
        _ => base,
    }
}

pub(crate) fn selected_row(theme: &Theme, _status: button::Status) -> button::Style {
    let scheme = scheme(theme);
    button_style(
        Some(scheme.selection),
        scheme.selection_text,
        Border::default().rounded(RADIUS),
    )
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
