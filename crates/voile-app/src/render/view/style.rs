use iced::{Color, Theme, color};

use crate::theme::{self, Scheme};

pub(crate) const TEXT_SIZE: f32 = 16.0;
pub(crate) const SMALL_SIZE: f32 = 14.0;
pub(crate) const CODE_SIZE: f32 = 14.0;
pub(crate) const RAW_SIZE: f32 = 13.0;
pub(crate) const LINE_HEIGHT: f32 = 1.6;
pub(crate) const CODE_LINE_HEIGHT: f32 = 1.45;
pub(crate) const BLOCK_SPACING: f32 = 14.0;
pub(crate) const MAX_WIDTH: f32 = 880.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Colors {
    pub text: Color,
    pub faded: Color,
    pub link: Color,
    pub broken: Color,
    pub emphasis: Color,
    pub code_background: Color,
    pub inline_code_background: Color,
    pub quote_bar: Color,
    pub mark: Color,
    pub mark_current: Color,
    pub selection: Color,
    scheme: &'static Scheme,
}

impl Colors {
    pub(crate) fn rule(&self) -> Color {
        Color {
            a: 0.6,
            ..self.quote_bar
        }
    }

    pub(crate) fn private(&self) -> Color {
        self.scheme.private
    }

    pub(crate) fn exposed(&self) -> Color {
        self.scheme.warning
    }

    pub(crate) fn from_theme(theme: &Theme) -> Self {
        let scheme = theme::scheme(theme);
        let text = scheme.text;
        let base = Self {
            text,
            faded: scheme.muted,
            link: scheme.link,
            broken: scheme.danger,
            emphasis: text,
            code_background: scheme.window,
            inline_code_background: Color { a: 0.1, ..text },
            quote_bar: scheme.border,
            mark: text,
            mark_current: text,
            selection: scheme.selection,
            scheme,
        };
        if scheme.dark {
            Self {
                emphasis: color!(0xc9_b3_f5),
                mark: color!(0x4a_3b_1c),
                mark_current: color!(0x6b_4c_10),
                ..base
            }
        } else {
            Self {
                emphasis: color!(0x6b_3e_91),
                broken: color!(0xa3_4a_00),
                code_background: color!(0xf2_eb_df),
                inline_code_background: Color { a: 0.07, ..text },
                mark: color!(0xf6_e2_a6),
                mark_current: color!(0xf3_cf_72),
                ..base
            }
        }
    }
}

pub(crate) fn heading_size(level: u8) -> f32 {
    match level {
        1 => 30.0,
        2 => 25.0,
        3 => 21.0,
        4 => 18.0,
        5 => 16.0,
        _ => 15.0,
    }
}
