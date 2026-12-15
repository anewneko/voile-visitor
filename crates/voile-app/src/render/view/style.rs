use iced::{Color, Theme, color};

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
    pub rule: Color,
    pub mark: Color,
    pub mark_current: Color,
    pub selection: Color,
}

impl Colors {
    pub(crate) fn from_theme(theme: &Theme) -> Self {
        let palette = theme.extended_palette();
        let text = palette.background.base.text;
        if palette.is_dark {
            Self {
                text,
                faded: Color { a: 0.6, ..text },
                link: color!(0x6c_b6_ff),
                broken: color!(0xf8_51_49),
                emphasis: color!(0xff_95_75),
                code_background: color!(0x2b_30_3b),
                inline_code_background: Color { a: 0.12, ..text },
                quote_bar: Color { a: 0.3, ..text },
                rule: Color { a: 0.2, ..text },
                mark: color!(0x6b_5a_14),
                mark_current: color!(0xb3_7d_00),
                selection: color!(0x3d_7e_d6, 0.55),
            }
        } else {
            Self {
                text,
                faded: Color { a: 0.6, ..text },
                link: color!(0x09_69_da),
                broken: color!(0xcf_22_2e),
                emphasis: color!(0xb5_40_1f),
                code_background: color!(0xf6_f8_fa),
                inline_code_background: Color { a: 0.08, ..text },
                quote_bar: Color { a: 0.2, ..text },
                rule: Color { a: 0.15, ..text },
                mark: color!(0xff_ef_9e),
                mark_current: color!(0xff_b9_38),
                selection: color!(0x33_8f_ff, 0.4),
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
