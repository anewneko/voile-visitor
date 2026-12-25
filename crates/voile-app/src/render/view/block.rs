use iced::widget::{checkbox, column, container, row, rule, space, text};
use iced::{Color, Element, Fill, Shrink, alignment, border};

use super::Look;
use super::style::{CODE_SIZE, LINE_HEIGHT, RAW_SIZE, SMALL_SIZE, heading_size};
use super::{copy, grid, inline};
use crate::render::Message;
use crate::render::document_font;
use crate::render::model::{Alignment, Code, ListItem, Node, Run, Table};
use crate::render::select;
use crate::render::zoom::Zoom;

const BULLETS: [&str; 3] = ["•", "◦", "▪"];
const INNER_SPACING: f32 = 10.0;
pub(crate) const HEADING_LINE_HEIGHT: f32 = 1.3;
const HEADING_RULE_GAP: f32 = 6.0;

pub(super) fn nodes<'a>(nodes: &'a [Node], look: Look<'a>) -> Element<'a, Message> {
    if let [only] = nodes {
        return node(only, look);
    }
    let mut piece = look.piece;
    column(nodes.iter().map(|item| {
        let inner = Look { piece, ..look };
        piece += select::count(std::slice::from_ref(item));
        node(item, inner)
    }))
    .spacing(look.px(INNER_SPACING))
    .into()
}

fn node<'a>(node: &'a Node, look: Look<'a>) -> Element<'a, Message> {
    match node {
        Node::Heading { level, text } => heading(*level, text, look),
        Node::Paragraph(runs) => inline::rich(runs, look, look.size, LINE_HEIGHT)
            .width(Fill)
            .into(),
        Node::Code(code) => code_block(code, look),
        Node::List { start, items } => list(*start, items, look),
        Node::Quote(body) => quote(body, look),
        Node::Rule => separator(look),
        Node::Table(table) => grid(table, look),
        Node::Footnote { number, body } => footnote(*number, body, look),
        Node::Raw(code) => inline::code(code, look, look.px(RAW_SIZE), true).into(),
    }
}

fn heading<'a>(level: u8, runs: &'a [Run], look: Look<'a>) -> Element<'a, Message> {
    let title: Element<'a, Message> = inline::rich(
        runs,
        look,
        look.px(heading_size(level)),
        HEADING_LINE_HEIGHT,
    )
    .width(Fill)
    .into();
    heading_frame(title, level, look.zoom, look.colors.rule())
}

pub(crate) fn heading_frame<'a, M: 'a>(
    title: Element<'a, M>,
    level: u8,
    zoom: Zoom,
    rule_color: Color,
) -> Element<'a, M> {
    if level <= 2 {
        column![title, rule_line(rule_color)]
            .spacing(zoom.scale(HEADING_RULE_GAP))
            .into()
    } else {
        title
    }
}

fn separator(look: Look<'_>) -> Element<'static, Message> {
    rule_line(look.colors.rule())
}

fn rule_line<'a, M: 'a>(color: Color) -> Element<'a, M> {
    rule::horizontal(1)
        .style(move |_| rule::Style {
            color,
            radius: border::Radius::default(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        })
        .into()
}

fn code_block<'a>(code: &'a Code, look: Look<'a>) -> Element<'a, Message> {
    let background = look.colors.code_background;
    let radius = look.px(6.0);
    let block = container(inline::code(code, look, look.px(CODE_SIZE), false))
        .padding(copy::CODE_PADDING.map(|length| look.px(length)))
        .width(Fill)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: border::rounded(radius),
            ..container::Style::default()
        });
    if code.text.is_empty() {
        block.into()
    } else {
        copy::with_button(block.into(), look)
    }
}

fn list<'a>(start: Option<u64>, items: &'a [ListItem], look: Look<'a>) -> Element<'a, Message> {
    let inner = Look {
        depth: look.depth + 1,
        ..look
    };
    let marker_width = start.map_or(look.size, |first| {
        let last = first.saturating_add(items.len() as u64);
        let digits = last.max(1).ilog10() + 1;
        look.size * (0.6 * f32::from(u8::try_from(digits).unwrap_or(u8::MAX)) + 0.6)
    });
    let mut piece = look.piece;
    column(items.iter().zip(0_u64..).map(|(item, offset)| {
        let inner = Look { piece, ..inner };
        piece += select::count(&item.body);
        let marker: Element<'a, Message> = match (item.task, start) {
            (Some(done), _) => task_marker(done, item.marker, look),
            (None, Some(first)) => text(format!("{}.", first.saturating_add(offset)))
                .font(document_font())
                .size(look.size)
                .line_height(LINE_HEIGHT)
                .width(marker_width)
                .align_x(alignment::Horizontal::Right)
                .into(),
            (None, None) => text(BULLETS[look.depth % BULLETS.len()])
                .font(document_font())
                .size(look.size)
                .line_height(LINE_HEIGHT)
                .width(marker_width)
                .align_x(alignment::Horizontal::Center)
                .into(),
        };
        row![marker, container(nodes(&item.body, inner)).width(Fill)]
            .spacing(look.px(8.0))
            .into()
    }))
    .spacing(look.px(4.0))
    .into()
}

fn task_marker(done: bool, marker: Option<usize>, look: Look<'_>) -> Element<'static, Message> {
    let line = look.size * LINE_HEIGHT;
    let block = look.block;
    let toggle = marker.map(|at| move |_| Message::ToggleTask { block, at });
    let boxed = checkbox(done)
        .size(look.size * 0.9)
        .on_toggle_maybe(toggle)
        .style(|theme, status| {
            let status = match status {
                checkbox::Status::Disabled { is_checked } => {
                    checkbox::Status::Active { is_checked }
                }
                other => other,
            };
            checkbox::primary(theme, status)
        });
    container(boxed).center_y(line).width(look.size).into()
}

fn quote<'a>(body: &'a [Node], look: Look<'a>) -> Element<'a, Message> {
    let bar = look.colors.quote_bar;
    row![
        container(space())
            .width(look.px(4.0))
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(bar.into()),
                ..container::Style::default()
            }),
        container(nodes(body, look)).width(Fill),
    ]
    .spacing(look.px(12.0))
    .height(Shrink)
    .into()
}

fn grid<'a>(data: &'a Table, look: Look<'a>) -> Element<'a, Message> {
    let width = data.header.len();
    let aligns = (0..width)
        .map(|index| match data.alignments.get(index) {
            Some(Alignment::Center) => alignment::Horizontal::Center,
            Some(Alignment::Right) => alignment::Horizontal::Right,
            Some(Alignment::Left) | None => alignment::Horizontal::Left,
        })
        .collect();
    let rows = std::iter::once(&data.header).chain(&data.rows);
    let cells = rows
        .enumerate()
        .flat_map(|(row, cells)| {
            (0..width).map(move |index| {
                let runs = cells.get(index).map_or(&[][..], Vec::as_slice);
                let cell_look = Look {
                    piece: look.piece + row * width + index,
                    ..look
                };
                inline::rich(runs, cell_look, look.size, LINE_HEIGHT)
            })
        })
        .collect();
    grid::grid(aligns, cells, look.zoom).into()
}

fn footnote<'a>(number: usize, body: &'a [Node], look: Look<'a>) -> Element<'a, Message> {
    let small = Look {
        size: look.px(SMALL_SIZE),
        ..look
    };
    row![
        text(format!("{number}."))
            .font(document_font())
            .size(look.px(SMALL_SIZE))
            .line_height(LINE_HEIGHT)
            .color(look.colors.faded),
        container(nodes(body, small)).width(Fill),
    ]
    .spacing(look.px(8.0))
    .into()
}
