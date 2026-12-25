use iced::widget::text::{IntoFragment, Span, Wrapping};
use iced::widget::{
    Column, column, container, opaque, responsive, rich_text, row, scrollable, space, span, text,
};
use iced::{Center, Element, Fill};
use voile_core::diff::{Hunk, Merge, Same, Segment, Side, Version};

use super::super::{Choice, backdrop};
use super::{Compare, style};
use crate::i18n::conflict::{Answer, Comparison as Words};
use crate::render::{Zoom, ui_bold_font};
use crate::theme::{self, Icon, Kind, Shape};

const CONTEXT: usize = 3;
const GAP: f32 = 12.0;
const TEXT_SIZE: f32 = 14.0;
const ONE_LINE_WIDTH: f32 = 740.0;
const FIXED_HELP_HEIGHT: f32 = 500.0;

pub(in crate::conflict) fn view<'a>(
    compare: &'a Compare,
    name: &str,
    zoom: Zoom,
    narrow: bool,
) -> Element<'a, Choice> {
    let name = name.to_owned();
    responsive(move |size| {
        let room = Room {
            narrow: narrow || size.width < ONE_LINE_WIDTH,
            short: size.height < FIXED_HELP_HEIGHT,
        };
        panel(compare, &name, zoom, room)
    })
    .into()
}

#[derive(Clone, Copy)]
struct Room {
    narrow: bool,
    short: bool,
}

fn panel<'a>(compare: &'a Compare, name: &str, zoom: Zoom, room: Room) -> Element<'a, Choice> {
    let merge = &compare.merge;
    let title = text(Words::Title {
        name: name.to_owned(),
    })
    .size(20);
    let help = text(Words::Help).size(13).style(style::faded(0.75));
    let toolbar = toolbar(merge, room.narrow);
    let segments = segments(merge, zoom).padding([0, 14]);
    let list = |content| scrollable(content).height(Fill).width(Fill);
    let panel = if room.short {
        let content = column![container(help).padding([0, 14]), headings(), segments];
        column![title, toolbar, list(content.spacing(12))]
    } else {
        let header = column![title, help].spacing(6);
        column![header, toolbar, headings(), list(column![segments])]
    };
    let panel = panel.spacing(12);
    let dialog = container(panel)
        .padding(20)
        .width(Fill)
        .height(Fill)
        .style(theme::style::card_dialog);
    opaque(
        container(dialog)
            .width(Fill)
            .height(Fill)
            .padding(16)
            .style(backdrop),
    )
}

fn toolbar(merge: &Merge, narrow: bool) -> Element<'_, Choice> {
    let total = merge.diff().hunk_count();
    let progress = if total == 0 {
        Words::Same
    } else {
        Words::Progress {
            total,
            chosen: merge.chosen(),
        }
    };
    let any = total > 0;
    let actions = row![
        action(
            Words::AllLeft,
            any.then_some(Choice::PickAll(Side::Mine)),
            false
        ),
        action(
            Words::AllRight,
            any.then_some(Choice::PickAll(Side::Theirs)),
            false
        ),
        action(Answer::Cancel, Some(Choice::Cancel), false),
        action(
            Words::Apply,
            merge.is_complete().then_some(Choice::Apply),
            true
        ),
    ]
    .spacing(8)
    .align_y(Center);
    let progress = text(progress).size(TEXT_SIZE);
    if narrow || !any {
        return column![progress, actions.wrap().vertical_spacing(8)]
            .spacing(8)
            .into();
    }
    row![progress, space::horizontal(), actions]
        .spacing(8)
        .align_y(Center)
        .into()
}

fn action<'a>(
    label: impl IntoFragment<'a>,
    choice: Option<Choice>,
    primary: bool,
) -> Element<'a, Choice> {
    let kind = if primary {
        Kind::Primary
    } else {
        Kind::Secondary
    };
    theme::button(label, Shape::Medium, kind)
        .on_press_maybe(choice)
        .into()
}

fn headings<'a>() -> Element<'a, Choice> {
    let heading = |label: Words, side: Side| {
        container(text(label).size(TEXT_SIZE).font(ui_bold_font()))
            .padding([4, 10])
            .width(Fill)
            .style(style::heading(side))
    };
    row![
        heading(Words::Mine, Side::Mine),
        heading(Words::Theirs, Side::Theirs),
    ]
    .spacing(GAP)
    .padding([0, 14])
    .into()
}

fn segments(merge: &Merge, zoom: Zoom) -> Column<'_, Choice> {
    let all = merge.diff().segments();
    let mut hunk_index = 0;
    let mut items = column![].spacing(8);
    for (index, segment) in all.iter().enumerate() {
        items = items.push(match segment {
            Segment::Same(lines) => same(lines, index == 0, index + 1 == all.len(), zoom),
            Segment::Changed(changed) => {
                let item = hunk(hunk_index, changed, merge.choice(hunk_index), zoom);
                hunk_index += 1;
                item
            }
        });
    }
    items
}

fn same(same: &Same, first: bool, last: bool, zoom: Zoom) -> Element<'_, Choice> {
    let lines: Vec<&str> = same.text.split('\n').collect();
    let head = if first { 0 } else { CONTEXT };
    let tail = if last { 0 } else { CONTEXT };
    let mut parts = column![].spacing(4);
    if head + tail >= lines.len() {
        return both(lines.join("\n"), zoom);
    }
    if head > 0 {
        parts = parts.push(both(lines[..head].join("\n"), zoom));
    }
    let hidden = lines.len() - head - tail;
    parts = parts.push(
        container(
            text(Words::Hidden { lines: hidden })
                .size(12)
                .style(style::faded(0.6)),
        )
        .center_x(Fill)
        .padding(2)
        .style(style::gap),
    );
    if tail > 0 {
        parts = parts.push(both(lines[lines.len() - tail..].join("\n"), zoom));
    }
    parts.into()
}

fn both<'a>(lines: String, zoom: Zoom) -> Element<'a, Choice> {
    let side = |lines: String| {
        container(
            text(lines)
                .size(zoom.scale(TEXT_SIZE))
                .wrapping(Wrapping::WordOrGlyph)
                .style(style::faded(0.6)),
        )
        .padding([0, 11])
        .width(Fill)
    };
    row![side(lines.clone()), side(lines)].spacing(GAP).into()
}

fn hunk(index: usize, hunk: &Hunk, choice: Option<Side>, zoom: Zoom) -> Element<'_, Choice> {
    column![
        text(Words::Hunk { number: index + 1 })
            .size(12)
            .style(style::faded(0.6)),
        row![
            side(index, &hunk.mine, Side::Mine, choice, zoom),
            side(index, &hunk.theirs, Side::Theirs, choice, zoom),
        ]
        .spacing(GAP),
    ]
    .spacing(2)
    .into()
}

fn side(
    index: usize,
    version: &Version,
    side: Side,
    choice: Option<Side>,
    zoom: Zoom,
) -> Element<'_, Choice> {
    let chosen = choice == Some(side);
    let alpha = if choice.is_some() && !chosen {
        0.5
    } else {
        1.0
    };
    let content: Element<'_, Choice> = if version.lines == 0 {
        text(Words::Absent)
            .size(zoom.scale(13.0))
            .style(style::faded(0.6))
            .into()
    } else {
        rich_text(spans(version, side))
            .size(zoom.scale(TEXT_SIZE))
            .wrapping(Wrapping::WordOrGlyph)
            .style(style::faded(alpha))
            .into()
    };
    let pick = match (side, chosen) {
        (Side::Mine, false) => theme::button(Words::TakeLeft, Shape::Small, Kind::Secondary),
        (Side::Theirs, false) => theme::button(Words::TakeRight, Shape::Small, Kind::Secondary),
        (Side::Mine, true) => {
            theme::button_with(Icon::Check, Words::TookLeft, Shape::Small, Kind::Selected)
        }
        (Side::Theirs, true) => {
            theme::button_with(Icon::Check, Words::TookRight, Shape::Small, Kind::Selected)
        }
    }
    .on_press(Choice::Pick(index, side));
    container(column![content, pick].spacing(8))
        .padding(10)
        .width(Fill)
        .style(style::hunk(side, choice))
        .into()
}

fn spans(version: &Version, side: Side) -> Vec<Span<'_, ()>> {
    let text = version.text.as_str();
    let mut spans = Vec::new();
    let mut at = 0;
    for mark in &version.marks {
        if mark.start > at {
            spans.push(span(&text[at..mark.start]));
        }
        spans.push(span(&text[mark.to_range()]).background(style::mark(side)));
        at = mark.end;
    }
    if at < text.len() {
        spans.push(span(&text[at..]));
    }
    spans
}
