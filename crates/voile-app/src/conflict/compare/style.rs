use iced::widget::{container, text};
use iced::{Color, Theme, border};
use voile_core::diff::Side;

const MINE_MARK: Color = Color::from_rgba(0.24, 0.47, 0.96, 0.32);
const THEIRS_MARK: Color = Color::from_rgba(0.13, 0.66, 0.32, 0.34);

pub(super) fn mark(side: Side) -> Color {
    match side {
        Side::Mine => MINE_MARK,
        Side::Theirs => THEIRS_MARK,
    }
}

fn tint(theme: &Theme, side: Side) -> Color {
    let palette = theme.extended_palette();
    match side {
        Side::Mine => palette.primary.base.color,
        Side::Theirs => palette.success.base.color,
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
            (Color { a: 0.35, ..base }, 1.0)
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
        let base = theme.extended_palette().background.base.text;
        text::Style {
            color: Some(Color { a: alpha, ..base }),
        }
    }
}

pub(super) fn gap(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style::default()
        .background(palette.background.weak.color)
        .border(border::rounded(4))
}
