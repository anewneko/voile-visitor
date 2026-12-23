use iced::widget::button::{self, Status};
use iced::{Background, Border, Color, Theme, border};

pub(crate) const DISABLED_ALPHA: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Primary,
    Secondary,
    Text,
    Danger,
    Selected,
    SelectedRow,
    Icon,
    LockOff,
    LockOn,
}

impl Kind {
    pub(crate) fn chosen(chosen: bool) -> Self {
        if chosen {
            Self::Selected
        } else {
            Self::Secondary
        }
    }

    pub(crate) fn row(chosen: bool) -> Self {
        if chosen {
            Self::SelectedRow
        } else {
            Self::Text
        }
    }

    pub(crate) fn is_chosen(self) -> bool {
        matches!(self, Self::Selected | Self::SelectedRow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Paint {
    pub(super) background: Option<Color>,
    pub(super) text: Color,
    pub(super) border: Option<Color>,
}

const fn rgb(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Color::from_rgb8(r, g, b)
}

const fn faded(color: Color) -> Color {
    Color {
        a: DISABLED_ALPHA,
        ..color
    }
}

impl Paint {
    const fn bare(text: u32) -> Self {
        Self {
            background: None,
            text: rgb(text),
            border: None,
        }
    }

    const fn flat(background: u32, text: u32) -> Self {
        Self {
            background: Some(rgb(background)),
            text: rgb(text),
            border: None,
        }
    }

    const fn framed(background: u32, text: u32, border: u32) -> Self {
        Self {
            background: Some(rgb(background)),
            text: rgb(text),
            border: Some(rgb(border)),
        }
    }

    fn disabled(self) -> Self {
        Self {
            background: self.background.map(faded),
            text: faded(self.text),
            border: self.border.map(faded),
        }
    }

    fn floating(self) -> Self {
        Self {
            background: self.background.map(|color| Color {
                a: FLOATING_ALPHA,
                ..color
            }),
            ..self
        }
    }
}

const FLOATING_ALPHA: f32 = 224.0 / 255.0;

type Skin = [Paint; 3];

struct Skins {
    primary: Skin,
    primary_disabled: Option<Paint>,
    secondary: Skin,
    text: Skin,
    danger: Skin,
    selected: Skin,
    selected_row: Skin,
    icon: Skin,
}

const PAPER: u32 = 0xfb_f7_ee;
const INK: u32 = 0x24_1b_2b;
const PLUM: u32 = 0x42_20_36;
const MAUVE: u32 = 0x0063_5064;

const DARK: Skins = Skins {
    primary: [
        Paint::framed(0x9f_34_4b, PAPER, 0xd5_66_75),
        Paint::framed(0xb0_3e_57, PAPER, 0xe5_8c_98),
        Paint::framed(0x7d_26_39, PAPER, 0xd5_66_75),
    ],
    primary_disabled: None,
    secondary: [
        Paint::framed(0x2e_24_35, PAPER, 0x89_79_8f),
        Paint::framed(0x43_34_4a, PAPER, 0xa5_95_aa),
        Paint::framed(0x1a_12_20, PAPER, 0xcb_be_cd),
    ],
    text: [
        Paint::bare(PAPER),
        Paint::flat(0x43_34_4a, PAPER),
        Paint::framed(0x1a_12_20, PAPER, 0xcb_be_cd),
    ],
    danger: [
        Paint::framed(0x2e_24_35, 0xff_8a_80, 0xff_8a_80),
        Paint::framed(0xff_8a_80, INK, 0xff_8a_80),
        Paint::framed(0xe0_65_5c, 0x1a_12_20, 0xff_b4_ad),
    ],
    selected: [
        Paint::framed(0x53_40_57, PAPER, 0xf3_cf_72),
        Paint::framed(0x65_4f_6a, PAPER, 0xf3_cf_72),
        Paint::framed(0x3d_2d_42, PAPER, 0xf3_cf_72),
    ],
    selected_row: [
        Paint::flat(0x53_40_57, PAPER),
        Paint::flat(0x65_4f_6a, PAPER),
        Paint::framed(0x3d_2d_42, PAPER, 0xcb_be_cd),
    ],
    icon: [
        Paint::bare(0xcb_be_cd),
        Paint::flat(0x43_34_4a, PAPER),
        Paint::framed(0x1a_12_20, PAPER, 0xcb_be_cd),
    ],
};

const LIGHT: Skins = Skins {
    primary: [
        Paint::framed(0x90_2e_47, PAPER, 0x6b_1f_36),
        Paint::framed(0xa8_3b_56, PAPER, 0x6b_1f_36),
        Paint::framed(0x6b_1f_36, PAPER, PLUM),
    ],
    primary_disabled: Some(Paint::framed(0xdc_d0_cb, 0x7a_6a_73, 0xb5_a6_ab)),
    secondary: [
        Paint::framed(PAPER, INK, 0x8c_7c_87),
        Paint::framed(0xe0_d3_d0, INK, 0x75_63_6f),
        Paint::framed(0xc9_b3_ba, INK, MAUVE),
    ],
    text: [
        Paint::bare(INK),
        Paint::flat(0xe0_d3_d0, INK),
        Paint::framed(0xc9_b3_ba, INK, MAUVE),
    ],
    danger: [
        Paint::framed(PAPER, 0xa3_26_1e, 0xa3_26_1e),
        Paint::framed(0xa3_26_1e, PAPER, 0xa3_26_1e),
        Paint::framed(0x7a_18_12, PAPER, 0x4f_0e_0a),
    ],
    selected: [
        Paint::framed(0xe9_d1_d7, PLUM, 0x74_23_3d),
        Paint::framed(0xdf_bf_c8, PLUM, 0x74_23_3d),
        Paint::framed(0xcd_a3_b0, PLUM, 0x74_23_3d),
    ],
    selected_row: [
        Paint::flat(0xe9_d1_d7, PLUM),
        Paint::flat(0xdf_bf_c8, PLUM),
        Paint::framed(0xcd_a3_b0, PLUM, MAUVE),
    ],
    icon: [
        Paint::bare(MAUVE),
        Paint::flat(0xe0_d3_d0, INK),
        Paint::framed(0xc9_b3_ba, INK, MAUVE),
    ],
};

pub(super) fn paint(dark: bool, kind: Kind, status: Status) -> Paint {
    let skins = if dark { &DARK } else { &LIGHT };
    let [active, hovered, pressed] = match kind {
        Kind::Primary => skins.primary,
        Kind::Secondary | Kind::LockOff => skins.secondary,
        Kind::Text => skins.text,
        Kind::Danger => skins.danger,
        Kind::Selected | Kind::LockOn => skins.selected,
        Kind::SelectedRow => skins.selected_row,
        Kind::Icon => skins.icon,
    };
    match (status, kind, skins.primary_disabled) {
        (Status::Active, Kind::LockOff, _) => active.floating(),
        (Status::Active, ..) => active,
        (Status::Hovered, ..) => hovered,
        (Status::Pressed, ..) => pressed,
        (Status::Disabled, Kind::Primary, Some(disabled)) => disabled,
        (Status::Disabled, ..) => active.disabled(),
    }
}

pub(crate) fn button_style(
    theme: &Theme,
    kind: Kind,
    status: Status,
    radius: border::Radius,
) -> button::Style {
    let paint = paint(super::scheme(theme).dark, kind, status);
    button::Style {
        background: paint.background.map(Background::Color),
        text_color: paint.text,
        border: Border {
            color: paint.border.unwrap_or(Color::TRANSPARENT),
            width: if paint.border.is_some() { 1.0 } else { 0.0 },
            radius,
        },
        ..button::Style::default()
    }
}
