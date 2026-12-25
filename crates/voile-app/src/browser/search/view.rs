use std::ops::Range;

use iced::font::Weight;
use iced::widget::text::{IntoFragment, Span};
use iced::widget::{
    Column, Row, checkbox, column, combo_box, container, mouse_area, rich_text, row, scrollable,
    span, text, text_input,
};
use iced::{Center, Element, Fill, Font, mouse};
use voile_core::search::{SearchHit, SearchResults, Snippet};
use voile_core::watch::same_path;

use super::dialog::{input_id, results_id};
use super::{SearchMessage, SearchPage};
use crate::browser::batch::BatchMessage;
use crate::browser::tagging::badge;
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::i18n::common::Common;
use crate::i18n::search::{Hit, Results, Search};
use crate::i18n::{Details, List, Phrase};
use crate::render::{self, DEFAULT_FONT};
use crate::theme::{self, Kind, Shape};

const MARK_FONT: Font = Font {
    weight: Weight::Bold,
    ..DEFAULT_FONT
};

fn search(message: SearchMessage) -> Message {
    Message::Search(message)
}

impl Browser {
    pub(in crate::browser) fn search_view<'a>(
        &'a self,
        page: &'a SearchPage,
    ) -> Element<'a, Message> {
        let input = text_input(&Search::Input.to_string(), &page.input)
            .id(input_id())
            .on_input(|text| search(SearchMessage::Input(text)))
            .on_submit(search(SearchMessage::Submit))
            .size(16)
            .padding(8)
            .style(theme::style::input);
        let go = theme::button(Search::Submit, Shape::Medium, Kind::Primary)
            .on_press(search(SearchMessage::Submit));
        let mut body = column![
            row![theme::focus_ring(input), go]
                .spacing(8)
                .align_y(Center)
        ]
        .spacing(14)
        .max_width(860);
        if let Some(scopes) = self.scope_row(page) {
            body = body.push(scopes);
        }
        body = body.push(self.filter_row(page));
        body = body.push(text(&summary(page)).size(14).style(faded_text));
        if let Some(batch) = self.batch_view(page) {
            body = body.push(batch);
        }
        if let Some(results) = &page.results {
            body = body.push(self.result_list(page, results));
        }
        scrollable(container(body).padding(24).center_x(Fill))
            .id(results_id())
            .on_scroll(|viewport| search(SearchMessage::Scrolled(viewport.absolute_offset().y)))
            .height(Fill)
            .into()
    }

    fn scope_row<'a>(&'a self, page: &'a SearchPage) -> Option<Element<'a, Message>> {
        let entries = self.libraries.entries();
        if entries.len() < 2 {
            return None;
        }
        let chosen = page
            .library
            .as_deref()
            .filter(|root| entries.iter().any(|entry| same_path(entry.root(), root)));
        let mut scopes = Row::new()
            .spacing(6)
            .align_y(Center)
            .push(text(Search::Scope).size(13).style(faded_text))
            .push(scope_button(Search::AllLibraries, chosen.is_none(), None));
        for entry in entries {
            let selected = chosen.is_some_and(|root| same_path(entry.root(), root));
            scopes = scopes.push(scope_button(
                entry.name(),
                selected,
                Some(entry.root().to_path_buf()),
            ));
        }
        Some(scopes.into())
    }

    fn filter_row<'a>(&'a self, page: &'a SearchPage) -> Element<'a, Message> {
        let mut filters = Row::new()
            .spacing(6)
            .align_y(Center)
            .push(text(Search::Tags).size(13).style(faded_text));
        for tag in &page.tags {
            filters = filters.push(
                theme::removable_chip(tag.as_str(), true)
                    .on_press(search(SearchMessage::RemoveTag(tag.clone()))),
            );
        }
        let add = combo_box(
            self.tagging.options(),
            &Search::AddTag.to_string(),
            None,
            |option| search(SearchMessage::AddTag(option.name)),
        )
        .size(13.0)
        .padding([4, 8])
        .width(200)
        .input_style(theme::style::input);
        let archived = checkbox(page.include_archived)
            .label(Common::IncludeArchived)
            .on_toggle(|include| search(SearchMessage::IncludeArchived(include)))
            .text_size(13);
        filters
            .push(theme::focus_ring(add))
            .push(archived)
            .wrap()
            .vertical_spacing(6)
            .into()
    }

    fn result_list<'a>(
        &'a self,
        page: &'a SearchPage,
        results: &'a SearchResults,
    ) -> Element<'a, Message> {
        let colors = render::Colors::from_theme(&self.theme());
        let mut list = Column::new().spacing(8);
        for (entry, problem) in &results.problems {
            list = list.push(
                text(Results::LibraryFailed {
                    name: entry.name(),
                    error: problem.clone().into(),
                })
                .size(13)
                .style(text::danger),
            );
        }
        for (index, hit) in results.hits.iter().enumerate() {
            let checked = page.batch.selection.contains(&hit.document.path);
            list = list.push(result_card(index, hit, &colors, checked));
        }
        if results.total > results.hits.len() {
            list = list.push(
                text(Results::TooMany {
                    limit: results.hits.len(),
                })
                .size(13)
                .style(faded_text),
            );
        }
        list.into()
    }
}

fn scope_button<'a>(
    label: impl IntoFragment<'a>,
    selected: bool,
    library: Option<std::path::PathBuf>,
) -> Element<'a, Message> {
    theme::button(label, Shape::Small, Kind::chosen(selected))
        .on_press(search(SearchMessage::Scope(library)))
        .into()
}

fn summary(page: &SearchPage) -> Phrase {
    let text = page.text.trim();
    match &page.results {
        None if page.is_searching() => Results::Searching.into(),
        None => Search::Help.into(),
        Some(results) if results.total == 0 && results.problems.is_empty() => {
            if text.is_empty() {
                Results::NoneTagged.into()
            } else {
                Results::NoneContaining {
                    text: text.to_owned(),
                }
                .into()
            }
        }
        Some(results) => {
            let total = results.total;
            if page.is_searching() {
                Results::FoundUpdating { total }.into()
            } else {
                Results::Found { total }.into()
            }
        }
    }
}

fn result_card<'a>(
    index: usize,
    hit: &'a SearchHit,
    colors: &render::Colors,
    checked: bool,
) -> Element<'a, Message> {
    let head = row![
        text(hit.document.display_title()).size(17),
        text(hit.library.name()).size(12).style(faded_text),
    ]
    .spacing(10)
    .align_y(Center);
    let mut details = vec![hit.document.relative.clone()];
    if !hit.section.is_empty() {
        let section = hit.section.join(" › ");
        details.push(Hit::Section { section }.to_string());
    }
    if hit.matches > 0 {
        details.push(Hit::Matches { count: hit.matches }.to_string());
    }
    let details = Details(details).to_string();
    let mut card = column![head, text(details).size(12).style(faded_text)].spacing(4);
    if let Some(labels) = labels(hit) {
        card = card.push(labels);
    }
    let card = card.push(rich_text(snippet_spans(&hit.snippet, colors)).size(14));
    let card = container(card)
        .padding([10, 14])
        .width(Fill)
        .style(theme::style::card);
    let card = mouse_area(card)
        .on_press(search(SearchMessage::Pick {
            index,
            background: false,
        }))
        .on_middle_press(search(SearchMessage::Pick {
            index,
            background: true,
        }))
        .interaction(mouse::Interaction::Pointer);
    let pick = checkbox(checked).on_toggle(move |selected| {
        search(SearchMessage::Batch(BatchMessage::Check(index, selected)))
    });
    row![pick, card].spacing(8).align_y(Center).into()
}

fn labels(hit: &SearchHit) -> Option<Element<'_, Message>> {
    let document = &hit.document;
    if document.tags.is_empty() && !document.archived {
        return None;
    }
    let mut labels = Row::new().spacing(8).align_y(Center);
    if document.archived {
        labels = labels.push(badge(Common::Archived));
    }
    if !document.tags.is_empty() {
        labels = labels.push(
            text(Hit::Tags {
                tags: List(document.tags.clone()),
            })
            .size(12)
            .style(faded_text),
        );
    }
    Some(labels.into())
}

fn snippet_spans<'a>(snippet: &'a Snippet, colors: &render::Colors) -> Vec<Span<'a, ()>> {
    let text = snippet.text.as_str();
    let ranges = || snippet.marks.iter().chain(&snippet.private);
    let mut cuts: Vec<usize> = ranges()
        .flat_map(|range| [range.start, range.end])
        .chain([0, text.len()])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter_map(|cut| {
            let (start, end) = (cut[0], cut[1]);
            let within = |ranges: &[Range<usize>]| {
                ranges
                    .iter()
                    .any(|range| range.start <= start && end <= range.end)
            };
            let mut piece = span(text.get(start..end)?);
            if within(&snippet.marks) {
                piece = piece.font(MARK_FONT).color(colors.emphasis);
            }
            if within(&snippet.private) {
                piece = piece.background(colors.private());
            }
            Some(piece)
        })
        .collect()
}
