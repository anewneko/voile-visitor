use iced::advanced::text::Span;
use iced::font::{self, Font};
use iced::{Color, Theme};

use super::display::{Display, Part};
use super::markup::Kind;
use crate::render::{DEFAULT_FONT, mono_font};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Colors {
    pub text: Color,
    pub muted: Color,
    pub link: Color,
    pub selection: Color,
    pub caret: Color,
    pub code: Color,
}

impl Colors {
    pub(crate) fn of(theme: &Theme) -> Self {
        let scheme = theme::scheme(theme);
        Self {
            text: scheme.text,
            muted: scheme.muted,
            link: scheme.link,
            selection: scheme.selection,
            caret: scheme.focus,
            code: Color {
                a: 0.12,
                ..scheme.muted
            },
        }
    }
}

pub(crate) fn spans(display: &Display, colors: &Colors) -> Vec<Span<'static>> {
    display
        .chunks
        .iter()
        .filter(|chunk| !chunk.display.is_empty())
        .map(|chunk| {
            let text = display.text[chunk.display.clone()].to_owned();
            let style = chunk.style;
            let mut chosen = if style.kind == Kind::Code {
                mono_font()
            } else {
                DEFAULT_FONT
            };
            if style.strong {
                chosen.weight = font::Weight::Bold;
            }
            if style.emphasis {
                chosen.style = font::Style::Italic;
            }
            let span = Span::new(text).font(Font { ..chosen });
            match chunk.part {
                Part::Marker => span.color(colors.muted),
                Part::Preedit => span.underline(true),
                _ if style.link.is_some() => span.color(colors.link).underline(true),
                _ if (style.kind == Kind::Code) => span.background(colors.code),
                _ => span,
            }
        })
        .collect()
}
