use iced::border::{Border, Radius};
use iced::widget::span;
use iced::widget::text::Span;
use iced::{Fill, Padding};

use super::Look;
use super::style::{CODE_LINE_HEIGHT, Colors};
use crate::render::Message;
use crate::render::model::{Code, Highlight, Mark, Privacy, Run};
use crate::render::picture::{ImageSpec, Shown};
use crate::render::select::{Figure, FigureStyle, Piece, initial_span, piece};
use crate::render::zoom::Zoom;

const CODE_RADIUS: f32 = 4.0;
const CODE_PADDING: f32 = 3.0;
const FOOTNOTE_SIZE: f32 = 12.0;
const PRIVATE_RADIUS: f32 = 3.0;

pub(super) fn rich<'a>(
    runs: &'a [Run],
    look: Look<'a>,
    size: f32,
    line_height: f32,
) -> Piece<'a, Message> {
    let links = look.links();
    let specs = look.media().specs;
    piece(spans(runs, look, size * line_height), look.key())
        .size(size)
        .line_height(line_height)
        .selected(look.selected(), look.colors.selection)
        .figures(figures(runs, look), figure_style(look))
        .on_link_click(move |index: usize| link_message(links, specs, index))
}

fn link_message(links: &[String], specs: &[ImageSpec], index: usize) -> Message {
    match index.checked_sub(links.len()) {
        None => Message::LinkClicked(links.get(index).cloned().unwrap_or_default()),
        Some(image) => Message::LoadImage(
            specs
                .get(image)
                .map_or_else(String::new, |spec| spec.src.clone()),
        ),
    }
}

pub(super) fn code<'a>(
    code: &'a Code,
    look: Look<'a>,
    size: f32,
    faded: bool,
) -> Piece<'a, Message> {
    let spans: Vec<Span<'a, usize>> = code
        .runs
        .iter()
        .map(|run| {
            let color = if faded {
                Some(look.colors.faded)
            } else {
                run.color
            };
            let piece = span(&code.text[run.range.clone()])
                .font(run.face.font())
                .color_maybe(color);
            highlighted(piece, run.highlight, &look.colors)
        })
        .collect();
    piece(spans, look.key())
        .size(size)
        .line_height(CODE_LINE_HEIGHT)
        .width(Fill)
        .selected(look.selected(), look.colors.selection)
}

fn spans<'a>(runs: &'a [Run], look: Look<'a>, line: f32) -> Vec<Span<'a, usize>> {
    runs.iter()
        .enumerate()
        .map(|(index, run)| {
            if let Mark::Image(index) = run.mark {
                let shown = look.media().shown(index);
                let figure =
                    initial_span(span(run.text.as_str()), &shown, line, look.zoom.factor());
                let target = match shown {
                    Shown::Blocked(_) => Some(look.links().len() + index),
                    _ => run.link,
                };
                return match target {
                    Some(target) => figure.link(target),
                    None => figure,
                };
            }
            let broken = run.link.is_some_and(|link| look.is_broken(link));
            let ends = private_ends(runs, index, |run| run.privacy);
            text_span(run, &look.colors, look.zoom, broken, ends)
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ends {
    pub(crate) first: bool,
    pub(crate) last: bool,
}

pub(crate) fn private_ends<T>(items: &[T], index: usize, privacy: impl Fn(&T) -> Privacy) -> Ends {
    let own = items.get(index).map(&privacy);
    let differs = |other: Option<&T>| other.map(&privacy) != own;
    Ends {
        first: index == 0 || differs(items.get(index - 1)),
        last: differs(items.get(index + 1)),
    }
}

pub(crate) fn text_span<'a>(
    run: &'a Run,
    colors: &Colors,
    zoom: Zoom,
    broken: bool,
    ends: Ends,
) -> Span<'a, usize> {
    let mut piece = span(run.text.as_str())
        .font(run.face.font())
        .strikethrough(run.strikethrough);
    if run.accent {
        piece = piece.color(colors.emphasis);
    }
    match run.mark {
        Mark::Plain | Mark::Image(_) => {}
        Mark::Faded => piece = piece.color(colors.faded),
        Mark::FootnoteReference => {
            piece = piece.color(colors.link).size(zoom.scale(FOOTNOTE_SIZE));
        }
        Mark::Code { first, last } => {
            piece = piece
                .background(colors.inline_code_background)
                .border(code_border(first, last, zoom.scale(CODE_RADIUS)))
                .padding(Padding {
                    left: if first { zoom.scale(CODE_PADDING) } else { 0.0 },
                    right: if last { zoom.scale(CODE_PADDING) } else { 0.0 },
                    ..Padding::ZERO
                });
        }
    }
    if let Some(link) = run.link {
        let color = if broken { colors.broken } else { colors.link };
        piece = piece.color(color).underline(true).link(link);
    }
    let background = match run.privacy {
        Privacy::None => None,
        Privacy::Private => Some(colors.private()),
        Privacy::Exposed => Some(colors.exposed()),
    };
    if let Some(background) = background {
        piece = piece.background(background).border(code_border(
            ends.first,
            ends.last,
            zoom.scale(PRIVATE_RADIUS),
        ));
    }
    highlighted(piece, run.highlight, colors)
}

fn figures(runs: &[Run], look: Look<'_>) -> Vec<Figure> {
    runs.iter()
        .enumerate()
        .filter_map(|(span, run)| match run.mark {
            Mark::Image(index) => Some(Figure {
                span,
                shown: look.media().shown(index),
            }),
            _ => None,
        })
        .collect()
}

fn figure_style(look: Look<'_>) -> FigureStyle {
    let colors = look.colors;
    FigureStyle {
        scale: look.zoom.factor(),
        action: colors.link,
        text: colors.faded,
        frame: colors.rule(),
        background: colors.code_background,
    }
}

fn highlighted<'a>(
    piece: Span<'a, usize>,
    highlight: Highlight,
    colors: &Colors,
) -> Span<'a, usize> {
    match highlight {
        Highlight::None => piece,
        Highlight::Match => piece.background(colors.mark),
        Highlight::Current => piece.background(colors.mark_current),
    }
}

fn code_border(first: bool, last: bool, radius: f32) -> Border {
    let left = if first { radius } else { 0.0 };
    let right = if last { radius } else { 0.0 };
    Border {
        radius: Radius {
            top_left: left,
            bottom_left: left,
            top_right: right,
            bottom_right: right,
        },
        ..Border::default()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use iced::{Color, Theme};
    use voile_core::document::Document;

    use super::spans;
    use crate::render::Page;
    use crate::render::model::Node;
    use crate::render::picture::Pictures;
    use crate::render::view::Look;
    use crate::render::view::style::{Colors, TEXT_SIZE};

    fn colors_by_text(source: &str, theme: &Theme) -> Vec<(String, Option<Color>)> {
        colors_with_broken(source, theme, &[])
    }

    fn colors_with_broken(
        source: &str,
        theme: &Theme,
        broken: &[&str],
    ) -> Vec<(String, Option<Color>)> {
        let page = Page::new(&Document::new(source), theme);
        let Node::Paragraph(runs) = &page.nodes(0)[0] else {
            panic!("應為段落");
        };
        let broken: HashSet<String> = broken.iter().map(|dest| (*dest).to_owned()).collect();
        let look = Look {
            colors: Colors::from_theme(theme),
            parsed: &page.blocks[0].parsed,
            broken: &broken,
            size: TEXT_SIZE,
            zoom: crate::render::Zoom::DEFAULT,
            depth: 0,
            block: 0,
            piece: 0,
            selection: None,
            copied: None,
            pictures: &Pictures::new(),
        };
        spans(runs, look, 25.6)
            .into_iter()
            .map(|span| (span.text.into_owned(), span.color))
            .collect()
    }

    fn color_of(spans: &[(String, Option<Color>)], text: &str) -> Option<Color> {
        spans
            .iter()
            .find(|(piece, _)| piece == text)
            .unwrap_or_else(|| panic!("找不到 {text:?}：{spans:?}"))
            .1
    }

    #[test]
    fn cjk_emphasis_takes_theme_accent_and_links_take_precedence() {
        let source = "一般 *強調* ***粗斜*** **粗體** *italic* [*連結強調*](./a.md)";
        for theme in [crate::theme::theme(false), crate::theme::theme(true)] {
            let colors = Colors::from_theme(&theme);
            let spans = colors_by_text(source, &theme);
            assert_eq!(color_of(&spans, "一般 "), None);
            assert_eq!(color_of(&spans, "強調"), Some(colors.emphasis));
            assert_eq!(color_of(&spans, "粗斜"), Some(colors.emphasis));
            assert_eq!(color_of(&spans, "粗體"), None);
            assert_eq!(color_of(&spans, "italic"), None);
            assert_eq!(color_of(&spans, "連結強調"), Some(colors.link));
        }
    }

    #[test]
    fn broken_links_take_the_error_color() {
        let source = "[好的](./a.md) [斷的](./gone.md) [*斷的強調*](./gone.md)";
        for theme in [crate::theme::theme(false), crate::theme::theme(true)] {
            let colors = Colors::from_theme(&theme);
            let spans = colors_with_broken(source, &theme, &["./gone.md"]);
            assert_eq!(color_of(&spans, "好的"), Some(colors.link));
            assert_eq!(color_of(&spans, "斷的"), Some(colors.broken));
            assert_eq!(color_of(&spans, "斷的強調"), Some(colors.broken));
        }
    }

    #[test]
    fn emphasis_accent_differs_between_themes_and_from_text_and_links() {
        let light = Colors::from_theme(&crate::theme::theme(false));
        let dark = Colors::from_theme(&crate::theme::theme(true));
        assert_ne!(light.emphasis, dark.emphasis);
        assert_ne!(light.broken, dark.broken);
        for colors in [light, dark] {
            assert_ne!(colors.emphasis, colors.text);
            assert_ne!(colors.emphasis, colors.link);
            assert_ne!(colors.broken, colors.link);
            assert_ne!(colors.broken, colors.emphasis);
        }
    }
}
