use iced::widget::text::Wrapping;
use iced::widget::{Column, button, column, container, scrollable, text};
use iced::{Center, Element, Fill, Shrink, padding};

use super::dropdown::dropdown;
use super::query::Place;
use super::source::Candidate;
use super::{CompletionMessage, LIST_HEIGHT, Listing, ROW_HEIGHT, Round, list_id};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::theme;

const TEXT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;
const SIDE: f32 = 10.0;
const INDENT: f32 = 16.0;

impl Browser {
    pub(in crate::browser) fn with_completion<'a>(
        &'a self,
        address: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let list = dropdown(
            self.completion.round.as_ref().map(panel),
            |forward| Message::Completion(CompletionMessage::Step { forward }),
            Message::Completion(CompletionMessage::Close),
        );
        column![address.into(), list].width(Fill).into()
    }
}

fn panel(round: &Round) -> Element<'_, Message> {
    let body = match &round.listing {
        Listing::Loading => note("讀取中…"),
        Listing::Failed(reason) => note(reason),
        Listing::Ready(candidates) if candidates.is_empty() => note(match round.query.place {
            Place::Folder { .. } => "沒有符合的資料夾或 Markdown 檔",
            Place::Sections { .. } => "沒有符合的章節",
        }),
        Listing::Ready(candidates) => {
            let current = round.current();
            let rows = candidates
                .iter()
                .enumerate()
                .map(|(index, candidate)| row(index, candidate, current == Some(index)));
            let list = scrollable(Column::with_children(rows).width(Fill))
                .id(list_id())
                .on_scroll(|viewport| {
                    Message::Completion(CompletionMessage::Scrolled(viewport.absolute_offset().y))
                })
                .height(Shrink);
            container(list).max_height(LIST_HEIGHT).into()
        }
    };
    container(body)
        .width(Fill)
        .padding(4)
        .style(theme::style::menu)
        .into()
}

fn row(index: usize, candidate: &Candidate, current: bool) -> Element<'_, Message> {
    let label = text(&candidate.label)
        .size(TEXT_SIZE)
        .wrapping(Wrapping::None);
    let left = SIDE + INDENT * f32::from(candidate.depth);
    button(container(label).height(Fill).align_y(Center).clip(true))
        .on_press(Message::Completion(CompletionMessage::Pick(index)))
        .width(Fill)
        .height(ROW_HEIGHT)
        .padding(padding::left(left).right(SIDE))
        .style(if current {
            theme::style::selected_row
        } else {
            theme::style::text_button
        })
        .into()
}

fn note(label: &str) -> Element<'_, Message> {
    container(
        text(label)
            .size(NOTE_SIZE)
            .wrapping(Wrapping::WordOrGlyph)
            .style(faded_text),
    )
    .padding([5.0, SIDE])
    .into()
}
