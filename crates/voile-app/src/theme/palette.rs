use iced::theme::Palette;
use iced::theme::palette::{
    Background, Danger, Extended, Pair, Primary, Secondary, Success, Warning, deviate, mix,
};
use iced::{Color, Theme, color};

use super::Scheme;

const SUCCESS_DARK: Color = color!(0xa9_d7_a0);
const SUCCESS_LIGHT: Color = color!(0x2e_6b_35);

pub(super) fn theme(scheme: &'static Scheme, name: &'static str) -> Theme {
    let palette = Palette {
        background: scheme.window,
        text: scheme.text,
        primary: scheme.button,
        success: success(scheme),
        warning: scheme.focus,
        danger: scheme.danger,
    };
    Theme::custom_with_fn(name, palette, move |_| extended(scheme))
}

fn success(scheme: &Scheme) -> Color {
    if scheme.dark {
        SUCCESS_DARK
    } else {
        SUCCESS_LIGHT
    }
}

fn pair(color: Color, text: Color) -> Pair {
    Pair { color, text }
}

pub(super) fn extended(scheme: &Scheme) -> Extended {
    let text = scheme.text;
    let window = scheme.window;
    let shade = |amount| pair(deviate(window, amount), text);
    let hover = mix(scheme.button, scheme.text, 0.15);
    Extended {
        background: Background {
            base: pair(window, text),
            weakest: shade(0.03),
            weaker: shade(0.07),
            weak: pair(scheme.reading, text),
            neutral: pair(mix(scheme.reading, scheme.border, 0.5), text),
            strong: pair(scheme.border, text),
            stronger: pair(scheme.border, text),
            strongest: pair(scheme.muted, window),
        },
        primary: Primary {
            base: pair(scheme.button, scheme.button_text),
            weak: pair(scheme.selection, scheme.selection_text),
            strong: pair(hover, scheme.button_text),
        },
        secondary: Secondary {
            base: pair(scheme.reading, text),
            weak: pair(window, text),
            strong: pair(scheme.selection, scheme.selection_text),
        },
        success: Success {
            base: pair(success(scheme), window),
            weak: pair(mix(success(scheme), window, 0.4), text),
            strong: pair(success(scheme), window),
        },
        warning: Warning {
            base: pair(scheme.focus, window),
            weak: pair(mix(scheme.focus, window, 0.4), text),
            strong: pair(scheme.focus, window),
        },
        danger: Danger {
            base: pair(scheme.danger, window),
            weak: pair(mix(scheme.danger, window, 0.4), text),
            strong: pair(scheme.danger, window),
        },
        is_dark: scheme.dark,
    }
}
