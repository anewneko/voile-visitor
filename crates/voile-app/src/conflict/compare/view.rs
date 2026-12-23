use iced::widget::text::{Span, Wrapping};
use iced::widget::{
    Column, button, column, container, opaque, rich_text, row, scrollable, space, span, text,
};
use iced::{Center, Element, Fill, Font};
use voile_core::diff::{Hunk, Merge, Same, Segment, Side, Version};

use super::super::{Choice, backdrop, card_style};
use super::{Compare, style};
use crate::render::Zoom;
use crate::theme;

const CONTEXT: usize = 3;
const GAP: f32 = 12.0;
const TEXT_SIZE: f32 = 14.0;
const HELP: &str = "左邊是我的版本（含分頁裡未存的變更），右邊是檔案目前的版本。\
                    每段差異選一邊，全部選好後按「套用合併結果」：結果會放回分頁，可以再編輯，\
                    確認後按 Ctrl+S 儲存。";

pub(in crate::conflict) fn view<'a>(
    compare: &'a Compare,
    name: &str,
    zoom: Zoom,
    narrow: bool,
) -> Element<'a, Choice> {
    let merge = &compare.merge;
    let header = column![
        text(format!("比對「{name}」")).size(20),
        text(HELP).size(13).style(style::faded(0.75)),
    ]
    .spacing(6);
    let panel = column![
        header,
        toolbar(merge, narrow),
        headings(),
        scrollable(segments(merge, zoom).padding([0, 14]))
            .height(Fill)
            .width(Fill),
    ]
    .spacing(12);
    let dialog = container(panel)
        .padding(20)
        .width(Fill)
        .height(Fill)
        .style(card_style);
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
        "兩個版本的內容相同（可能只有換行格式不同）。".to_owned()
    } else {
        format!("共 {total} 段差異，已選 {} 段", merge.chosen())
    };
    let any = total > 0;
    let actions = row![
        action(
            "全部採用左邊",
            any.then_some(Choice::PickAll(Side::Mine)),
            false
        ),
        action(
            "全部採用右邊",
            any.then_some(Choice::PickAll(Side::Theirs)),
            false
        ),
        action("取消", Some(Choice::Cancel), false),
        action(
            "套用合併結果",
            merge.is_complete().then_some(Choice::Apply),
            true
        ),
    ]
    .spacing(8)
    .align_y(Center);
    let progress = text(progress).size(TEXT_SIZE);
    if narrow {
        return column![progress, actions.wrap().vertical_spacing(8)]
            .spacing(8)
            .into();
    }
    row![progress, space::horizontal(), actions]
        .spacing(8)
        .align_y(Center)
        .into()
}

fn action(label: &str, choice: Option<Choice>, primary: bool) -> Element<'_, Choice> {
    button(text(label).size(TEXT_SIZE))
        .on_press_maybe(choice)
        .padding([6, 14])
        .style(if primary {
            theme::style::primary_button
        } else {
            theme::style::secondary_button
        })
        .into()
}

fn headings<'a>() -> Element<'a, Choice> {
    let heading = |label: &'a str, side: Side| {
        container(text(label).size(TEXT_SIZE).font(Font {
            weight: iced::font::Weight::Bold,
            ..Font::DEFAULT
        }))
        .padding([4, 10])
        .width(Fill)
        .style(style::heading(side))
    };
    row![
        heading("我的版本（左）", Side::Mine),
        heading("檔案目前的版本（右）", Side::Theirs),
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
            text(format!("⋯ 相同的 {hidden} 行 ⋯"))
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
        text(format!("第 {} 段", index + 1))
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
        text("（這一邊沒有這段）")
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
    let label = match (side, chosen) {
        (Side::Mine, false) => "採用左邊",
        (Side::Mine, true) => "✓ 已採用左邊",
        (Side::Theirs, false) => "採用右邊",
        (Side::Theirs, true) => "✓ 已採用右邊",
    };
    let pick = button(text(label).size(13))
        .on_press(Choice::Pick(index, side))
        .padding([4, 10])
        .style(if chosen {
            theme::style::primary_button
        } else {
            theme::style::secondary_button
        });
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
