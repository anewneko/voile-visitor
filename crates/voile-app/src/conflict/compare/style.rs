use iced::widget::{container, text};
use iced::{Color, Theme, border, color};
use voile_core::diff::Side;

use crate::theme;

const MINE_MARK: Color = Color::from_rgba(0.49, 0.30, 0.73, 0.30);
const THEIRS_MARK: Color = Color::from_rgba(0.91, 0.69, 0.19, 0.35);
const MINE_DARK: Color = color!(0xc9_b3_f5);
const MINE_LIGHT: Color = color!(0x6b_3e_91);
const THEIRS_DARK: Color = color!(0xf3_cf_72);
const THEIRS_LIGHT: Color = color!(0x8a_5a_00);

pub(super) fn mark(side: Side) -> Color {
    match side {
        Side::Mine => MINE_MARK,
        Side::Theirs => THEIRS_MARK,
    }
}

fn tint(theme: &Theme, side: Side) -> Color {
    let dark = theme::scheme(theme).dark;
    match (side, dark) {
        (Side::Mine, true) => MINE_DARK,
        (Side::Mine, false) => MINE_LIGHT,
        (Side::Theirs, true) => THEIRS_DARK,
        (Side::Theirs, false) => THEIRS_LIGHT,
    }
}

pub(super) fn hunk(side: Side, choice: Option<Side>) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let base = tint(theme, side);
        let chosen = choice == Some(side);
        let rejected = choice.is_some() && !chosen;
        let fill = if rejected { 0.04 } else { 0.10 };
        let (edge, width) = if chosen {
            (base, 2.0)
        } else {
            (Color { a: 0.45, ..base }, 1.0)
        };
        container::Style::default()
            .background(Color { a: fill, ..base })
            .border(border::rounded(6).color(edge).width(width))
    }
}

pub(super) fn heading(side: Side) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let base = tint(theme, side);
        container::Style::default()
            .background(Color { a: 0.16, ..base })
            .border(border::rounded(6))
    }
}

pub(super) fn faded(alpha: f32) -> impl Fn(&Theme) -> text::Style {
    move |theme| {
        let base = theme::scheme(theme).text;
        text::Style {
            color: Some(Color { a: alpha, ..base }),
        }
    }
}

pub(super) fn gap(theme: &Theme) -> container::Style {
    container::Style::default()
        .background(theme::scheme(theme).window)
        .border(border::rounded(4))
}

#[cfg(test)]
mod tests {
    use iced::Color;
    use voile_core::diff::Side;

    use super::{mark, tint};
    use crate::theme::{self, contrast};

    fn over(top: Color, bottom: Color) -> Color {
        let blend = |a: f32, b: f32| a * top.a + b * (1.0 - top.a);
        Color::from_rgb(
            blend(top.r, bottom.r),
            blend(top.g, bottom.g),
            blend(top.b, bottom.b),
        )
    }

    #[test]
    fn compare_colors_keep_text_readable_and_edges_visible() {
        for dark in [false, true] {
            let theme = theme::theme(dark);
            let scheme = theme::scheme(&theme);
            for side in [Side::Mine, Side::Theirs] {
                let tint = tint(&theme, side);
                let fill = over(Color { a: 0.10, ..tint }, scheme.reading);
                let marked = over(mark(side), fill);
                assert!(
                    contrast(scheme.text, marked) >= 4.5,
                    "{side:?} 標示 dark={dark}"
                );
                assert!(
                    contrast(tint, scheme.reading) >= 3.0,
                    "{side:?} 外框 dark={dark}"
                );
            }
        }
    }
}
