use iced::font::Weight;
use iced::widget::text::Span;
use iced::widget::{Column, checkbox, column, rich_text, row, span, text, text_input};
use iced::{Center, Color, Element, Font};
use voile_core::batch::{Excerpt, ReplacePreview};

use super::preview::{Previewed, ReplaceState};
use super::view::{card, close_button};
use super::{Batch, BatchMessage, batch, find_input_id, with_input_id};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::batch::Replace;
use crate::i18n::common::Common;
use crate::render::{self, DEFAULT_FONT};
use crate::theme::{self, Kind, Shape};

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
        let find = text_input(&Replace::Find.to_string(), &replace.find)
            .id(find_input_id())
            .on_input(|text| batch(BatchMessage::Find(text)))
            .on_submit(batch(BatchMessage::Submit))
            .size(14)
            .padding([6, 8])
            .style(theme::style::input);
        let with = text_input(&Replace::With.to_string(), &replace.with)
            .id(with_input_id())
            .on_input(|text| batch(BatchMessage::With(text)))
            .on_submit(batch(BatchMessage::Submit))
            .size(14)
            .padding([6, 8])
            .style(theme::style::input);
        let ready = !replace.find.is_empty() && !replace.loading;
        let preview = theme::button(Replace::Preview, Shape::Small, Kind::Primary)
            .on_press_maybe(ready.then(|| batch(BatchMessage::Submit)));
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
            text(Replace::Note).size(12).style(faded_text),
        ]
        .spacing(8);
        if replace.loading {
            panel = panel.push(text(Replace::Loading).size(13).style(faded_text));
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
        list = list.push(text(Replace::Nothing).size(13));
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
    let mut notes: Vec<Phrase> = Vec::new();
    if result.unmatched > 0 {
        let count = result.unmatched;
        notes.push(Replace::Unmatched { count }.into());
    }
    for path in &result.held {
        let reason = Replace::Held.into();
        let name = name(state, path);
        notes.push(Common::Because { name, reason }.into());
    }
    for skipped in &result.skipped {
        let reason = skipped.reason.clone().into();
        let name = name(state, &skipped.path);
        notes.push(Common::Because { name, reason }.into());
    }
    for note in &notes {
        list = list.push(text(note).size(12).style(faded_text));
    }
    let apply = theme::button(
        Replace::Submit {
            documents: chosen.len(),
            occurrences,
        },
        Shape::Small,
        Kind::Primary,
    )
    .on_press_maybe((!chosen.is_empty()).then(|| batch(BatchMessage::Apply)));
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
        .label(Replace::Matches {
            name: name(state, &preview.path),
            count: preview.count,
        })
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
            text(Replace::MoreMatches {
                count: preview.count - preview.excerpts.len(),
            })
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
        span(Replace::ChangeStart),
        span(excerpt.found.as_str()).strikethrough(true),
        span(" → "),
    ];
    let with = if with.is_empty() {
        span(Replace::Removed)
    } else {
        span(with)
    };
    spans.push(with.font(NEW_FONT).color(accent));
    spans.push(span(Replace::ChangeEnd));
    spans.push(span(excerpt.after.as_str()));
    spans
}

fn name(state: &Batch, path: &std::path::Path) -> String {
    state.selection.get(path).map_or_else(
        || path.display().to_string(),
        |document| {
            let (title, place) = (document.title.clone(), document.relative.clone());
            Replace::Document { title, place }.to_string()
        },
    )
}
