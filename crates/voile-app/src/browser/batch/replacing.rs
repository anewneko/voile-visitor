use iced::font::Weight;
use iced::widget::text::Span;
use iced::widget::{Column, button, checkbox, column, rich_text, row, span, text, text_input};
use iced::{Center, Color, Element, Font};
use voile_core::batch::{Excerpt, ReplacePreview};

use super::preview::{Previewed, ReplaceState};
use super::view::{card, close_button};
use super::{Batch, BatchMessage, batch, find_input_id, with_input_id};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::render::{self, DEFAULT_FONT};
use crate::theme;

const HELP: &str = "完全相符、區分大小寫（不是正規表示式）；frontmatter 內的文字不會被取代。";
const NEW_FONT: Font = Font {
    weight: Weight::Bold,
    ..DEFAULT_FONT
};

impl Browser {
    pub(super) fn replace_panel<'a>(
        &self,
        state: &'a Batch,
        replace: &'a ReplaceState,
    ) -> Element<'a, Message> {
        let find = text_input("尋找", &replace.find)
            .id(find_input_id())
            .on_input(|text| batch(BatchMessage::Find(text)))
            .on_submit(batch(BatchMessage::Submit))
            .size(14)
            .padding([6, 8])
            .style(theme::style::input);
        let with = text_input("取代為（可以留空）", &replace.with)
            .id(with_input_id())
            .on_input(|text| batch(BatchMessage::With(text)))
            .on_submit(batch(BatchMessage::Submit))
            .size(14)
            .padding([6, 8])
            .style(theme::style::input);
        let ready = !replace.find.is_empty() && !replace.loading;
        let preview = button(text("預覽").size(13))
            .on_press_maybe(ready.then(|| batch(BatchMessage::Submit)))
            .padding([5, 12])
            .style(theme::style::primary_button);
        let mut panel = column![
            row![
                theme::focus_ring(find),
                text("→").size(14),
                theme::focus_ring(with),
                preview,
                close_button()
            ]
            .spacing(8)
            .align_y(Center),
            text(HELP).size(12).style(faded_text),
        ]
        .spacing(8);
        if replace.loading {
            panel = panel.push(text("預覽中…").size(13).style(faded_text));
        }
        if let Some(result) = &replace.result {
            let accent = render::Colors::from_theme(&self.theme()).emphasis;
            panel = panel.push(preview_list(state, result, accent));
        }
        card(panel)
    }
}

fn preview_list<'a>(
    state: &'a Batch,
    result: &'a Previewed,
    accent: Color,
) -> Element<'a, Message> {
    let chosen: Vec<&ReplacePreview> = result.chosen().collect();
    let occurrences: usize = chosen.iter().map(|row| row.count).sum();
    let mut list = Column::new().spacing(8);
    if result.rows.is_empty() {
        list = list.push(text("已選的文件中沒有找到這段文字。").size(13));
    }
    for (index, row) in result.rows.iter().enumerate() {
        list = list.push(preview_row(
            state,
            index,
            row.include,
            &row.preview,
            &result.with,
            accent,
        ));
    }
    let mut notes = Vec::new();
    if result.unmatched > 0 {
        notes.push(format!("另有 {} 份沒有命中。", result.unmatched));
    }
    for path in &result.held {
        notes.push(format!(
            "{}：有未存的變更或草稿，不會取代（請先存檔或捨棄）",
            name(state, path)
        ));
    }
    for skipped in &result.skipped {
        notes.push(format!(
            "{}：{}",
            name(state, &skipped.path),
            skipped.reason
        ));
    }
    for note in notes {
        list = list.push(text(note).size(12).style(faded_text));
    }
    let apply = button(
        text(format!(
            "取代 {} 份文件中的 {occurrences} 處…",
            chosen.len()
        ))
        .size(13),
    )
    .on_press_maybe((!chosen.is_empty()).then(|| batch(BatchMessage::Apply)))
    .padding([5, 12])
    .style(theme::style::primary_button);
    list.push(apply).into()
}

fn preview_row<'a>(
    state: &'a Batch,
    index: usize,
    include: bool,
    preview: &'a ReplacePreview,
    with: &'a str,
    accent: Color,
) -> Element<'a, Message> {
    let head = checkbox(include)
        .label(format!(
            "{}　命中 {} 處",
            name(state, &preview.path),
            preview.count
        ))
        .on_toggle(move |include| batch(BatchMessage::Include(index, include)))
        .text_size(13);
    let mut lines = Column::new().spacing(2).push(head);
    for excerpt in &preview.excerpts {
        lines = lines.push(container_line(
            rich_text(excerpt_spans(excerpt, with, accent)).size(13),
        ));
    }
    if preview.count > preview.excerpts.len() {
        lines = lines.push(
            text(format!(
                "…還有 {} 處",
                preview.count - preview.excerpts.len()
            ))
            .size(12)
            .style(faded_text),
        );
    }
    lines.into()
}

fn container_line<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    iced::widget::container(content).padding([0, 28]).into()
}

fn excerpt_spans<'a>(excerpt: &'a Excerpt, with: &'a str, accent: Color) -> Vec<Span<'a, ()>> {
    let mut spans = vec![
        span(excerpt.before.as_str()),
        span("［"),
        span(excerpt.found.as_str()).strikethrough(true),
        span(" → "),
    ];
    let with = if with.is_empty() {
        "（刪除）"
    } else {
        with
    };
    spans.push(span(with).font(NEW_FONT).color(accent));
    spans.push(span("］"));
    spans.push(span(excerpt.after.as_str()));
    spans
}

fn name(state: &Batch, path: &std::path::Path) -> String {
    state.selection.get(path).map_or_else(
        || path.display().to_string(),
        |document| format!("{}（{}）", document.title, document.relative),
    )
}
