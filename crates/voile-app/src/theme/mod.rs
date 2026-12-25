mod button;
#[cfg(test)]
mod contrast;
mod focus;
mod icon;
mod paint;
mod palette;
mod segments;
#[cfg(test)]
mod spec;
pub(crate) mod style;

#[cfg(test)]
pub(crate) mod tests;

use std::sync::LazyLock;

use iced::widget::{container, text};
use iced::{Color, Element, Theme, color};

#[cfg(test)]
pub(crate) use button::Button;
pub(crate) use button::{
    IconShape, Shape, button, button_with, chip_frame, chip_name, icon_button, label,
    removable_chip, shaped,
};
#[cfg(test)]
pub(crate) use contrast::contrast;
pub(crate) use focus::focus_ring;
pub(crate) use icon::{ICON_SIZE, Icon, glyph};
pub(crate) use paint::{DISABLED_ALPHA, Kind, button_style};
pub(crate) use segments::segments;

pub(crate) fn user_text<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(content).wrapping(text::Wrapping::WordOrGlyph)
}

pub(crate) fn hint<'a, M: 'a>(label: impl text::IntoFragment<'a>) -> Element<'a, M> {
    container(user_text(label).size(12))
        .padding([3, 6])
        .style(style::tooltip)
        .into()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scheme {
    pub window: Color,
    pub reading: Color,
    pub text: Color,
    pub muted: Color,
    pub link: Color,
    pub button: Color,
    pub button_text: Color,
    pub border: Color,
    pub selection: Color,
    pub selection_text: Color,
    pub focus: Color,
    pub danger: Color,
    pub private: Color,
    pub warning: Color,
    pub dark: bool,
}

pub(crate) const DARK: Scheme = Scheme {
    window: color!(0x24_1b_2b),
    reading: color!(0x2e_24_35),
    text: color!(0xfb_f7_ee),
    muted: color!(0xcb_be_cd),
    link: color!(0xf3_cf_72),
    button: color!(0x9f_34_4b),
    button_text: color!(0xfb_f7_ee),
    border: color!(0x89_79_8f),
    selection: color!(0x53_40_57),
    selection_text: color!(0xfb_f7_ee),
    focus: color!(0xf3_cf_72),
    danger: color!(0xff_8a_80),
    private: color!(0x33_40_5e),
    warning: color!(0x63_2d_14),
    dark: true,
};

pub(crate) const LIGHT: Scheme = Scheme {
    window: color!(0xee_e6_db),
    reading: color!(0xfb_f7_ee),
    text: color!(0x24_1b_2b),
    muted: color!(0x63, 0x50, 0x64),
    link: color!(0x84_2e_45),
    button: color!(0x90_2e_47),
    button_text: color!(0xfb_f7_ee),
    border: color!(0x8c_7c_87),
    selection: color!(0xe9_d1_d7),
    selection_text: color!(0x42_20_36),
    focus: color!(0x74_23_3d),
    danger: color!(0xa3_26_1e),
    private: color!(0xdd_e3_f0),
    warning: color!(0xff_da_bc),
    dark: false,
};

static DARK_THEME: LazyLock<Theme> = LazyLock::new(|| palette::theme(&DARK, "Voile Visitor Dark"));
static LIGHT_THEME: LazyLock<Theme> =
    LazyLock::new(|| palette::theme(&LIGHT, "Voile Visitor Light"));

pub(crate) fn theme(dark: bool) -> Theme {
    if dark {
        DARK_THEME.clone()
    } else {
        LIGHT_THEME.clone()
    }
}

pub(crate) fn scheme(theme: &Theme) -> &'static Scheme {
    if theme.extended_palette().is_dark {
        &DARK
    } else {
        &LIGHT
    }
}
