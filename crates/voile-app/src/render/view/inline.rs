use iced::border::{Border, Radius};
use iced::widget::text::Span;
use iced::widget::{rich_text, span};
use iced::{Element, Padding};

use super::Look;
use super::style::CODE_LINE_HEIGHT;
use crate::render::Message;
use crate::render::model::{Code, Mark, Run};

const CODE_RADIUS: f32 = 4.0;
const CODE_PADDING: f32 = 3.0;
const FOOTNOTE_SIZE: f32 = 12.0;

pub(super) fn rich<'a>(
    runs: &'a [Run],
    look: Look<'a>,
    size: f32,
    line_height: f32,
) -> Element<'a, Message> {
    let links = look.links;
    rich_text(spans(runs, look))
        .size(size)
        .line_height(line_height)
        .on_link_click(move |index: usize| {
            Message::LinkClicked(links.get(index).cloned().unwrap_or_default())
        })
        .into()
}

pub(super) fn code<'a>(
    code: &'a Code,
    look: Look<'a>,
    size: f32,
    faded: bool,
) -> Element<'a, Message> {
    let spans: Vec<Span<'a, usize>> = code
        .runs
        .iter()
        .map(|run| {
            let color = if faded {
                Some(look.colors.faded)
            } else {
                run.color
            };
            span(&code.text[run.range.clone()])
                .font(run.face.font())
                .color_maybe(color)
        })
        .collect();
    rich_text(spans)
        .size(size)
        .line_height(CODE_LINE_HEIGHT)
        .wrapping(iced::widget::text::Wrapping::None)
        .into()
}

fn spans<'a>(runs: &'a [Run], look: Look<'a>) -> Vec<Span<'a, usize>> {
    runs.iter()
        .map(|run| {
            let mut piece = span(run.text.as_str())
                .font(run.face.font())
                .strikethrough(run.strikethrough);
            match run.mark {
                Mark::Plain => {}
                Mark::Faded => piece = piece.color(look.colors.faded),
                Mark::FootnoteReference => {
                    piece = piece.color(look.colors.link).size(FOOTNOTE_SIZE);
                }
                Mark::Code { first, last } => {
                    piece = piece
                        .background(look.colors.inline_code_background)
                        .border(code_border(first, last))
                        .padding(Padding {
                            left: if first { CODE_PADDING } else { 0.0 },
                            right: if last { CODE_PADDING } else { 0.0 },
                            ..Padding::ZERO
                        });
                }
            }
            if let Some(link) = run.link {
                piece = piece.color(look.colors.link).underline(true).link(link);
            }
            piece
        })
        .collect()
}

fn code_border(first: bool, last: bool) -> Border {
    let left = if first { CODE_RADIUS } else { 0.0 };
    let right = if last { CODE_RADIUS } else { 0.0 };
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
