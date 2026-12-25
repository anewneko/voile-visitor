use iced::widget::{Column, column, container, row, scrollable, text, text_input, tooltip};
use iced::{Center, Element, Fill, Shrink};
use voile_core::library::LibraryEntry;

use super::{LibraryMessage, Status, beside};
use crate::browser::search::SearchMessage;
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::i18n::Details;
use crate::i18n::library::{AccessSwitch, Count, Page, State, Summary};
use crate::theme::{self, Kind, Shape};

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

impl Browser {
    pub(in crate::browser) fn library_page(&self) -> Element<'_, Message> {
        let libraries = &self.libraries;
        let mut body = column![text(Page::Intro).size(14).style(faded_text)]
            .spacing(16)
            .max_width(760);
        if let Some(problem) = libraries.problem() {
            body = body.push(theme::user_text(problem).size(14).style(text::danger));
        }
        let entries = libraries.entries();
        if entries.is_empty() {
            body = body.push(text(Page::Empty).size(15));
        } else {
            body = body.push(self.library_search_box());
            if let Some(tags) = self.tag_cloud() {
                body = body.push(tags);
            }
            let rows = entries.iter().map(|entry| self.library_row(entry));
            body = body
                .push(Column::with_children(rows).spacing(10))
                .push(text(AccessSwitch::Note).size(13).style(faded_text));
        }
        let add = theme::button(Page::Add, Shape::Medium, Kind::Primary)
            .on_press_maybe(libraries.can_add().then_some(library(LibraryMessage::Add)));
        body = body
            .push(add)
            .push(text(Page::Rules).size(12).style(faded_text));
        scrollable(container(body).padding(24).center_x(Fill))
            .height(Shrink)
            .into()
    }

    fn library_search_box(&self) -> Element<'_, Message> {
        let input = text_input(
            &Page::SearchInput.to_string(),
            self.searches.library_input(),
        )
        .on_input(|text| Message::Search(SearchMessage::LibraryInput(text)))
        .on_submit(Message::Search(SearchMessage::LibrarySubmit))
        .padding(6)
        .style(theme::style::input);
        let go = theme::button(Page::Search, Shape::Medium, Kind::Primary)
            .on_press(Message::Search(SearchMessage::LibrarySubmit));
        row![theme::focus_ring(input), go]
            .spacing(8)
            .align_y(Center)
            .into()
    }

    fn library_row<'a>(&'a self, entry: &'a LibraryEntry) -> Element<'a, Message> {
        let id = entry.id();
        let status = self.libraries.status(id);
        let state = theme::user_text(describe(status)).size(13);
        let state = if is_problem(status) {
            state.style(text::danger)
        } else {
            state
        };
        let name = theme::user_text(entry.name()).size(18);
        let name: Element<'_, Message> = match self.access_mark(entry) {
            Some(mark) => beside(name, mark).into(),
            None => name.into(),
        };
        let details = column![
            name,
            text(entry.root().display().to_string())
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph)
                .style(faded_text),
            row![text(self.count_label(entry)).size(13), state]
                .spacing(16)
                .wrap()
                .vertical_spacing(4),
        ]
        .spacing(4)
        .width(Fill);
        let rescan = theme::button(Page::Rescan, Shape::Small, Kind::Secondary)
            .on_press(library(LibraryMessage::Rescan(id.clone())));
        let remove = theme::button(Page::Remove, Shape::Small, Kind::Secondary)
            .on_press(library(LibraryMessage::Remove(id.clone())));
        let actions = row![
            self.broken_button(entry),
            tooltip(rescan, hint(Page::RescanTip), tooltip::Position::Bottom),
            tooltip(remove, hint(Page::RemoveTip), tooltip::Position::Bottom),
        ]
        .spacing(8);
        let mut card = column![
            row![details, actions].spacing(12).align_y(Center),
            self.access_switch(entry),
        ]
        .spacing(8);
        if let Some(broken) = self.broken_section(entry) {
            card = card.push(broken);
        }
        container(card)
            .padding([12, 16])
            .width(Fill)
            .style(theme::style::card)
            .into()
    }

    pub(in crate::browser) fn library_summary(&self) -> Element<'_, Message> {
        let entries = self.libraries.entries();
        let mut body = column![text(Summary::Title).size(18)]
            .spacing(8)
            .max_width(640);
        if entries.is_empty() {
            body = body.push(text(Summary::Empty).size(13).style(faded_text));
        }
        for entry in entries {
            let status = self.libraries.status(entry.id());
            let details = Details(vec![
                self.count_label(entry).to_string(),
                brief(status).to_string(),
            ]);
            body = body.push(
                row![
                    text(entry.name()).size(15),
                    text(details.to_string()).size(13).style(faded_text),
                ]
                .spacing(12)
                .align_y(Center),
            );
        }
        let manage = theme::button(Summary::Manage, Shape::Medium, Kind::Secondary)
            .on_press(library(LibraryMessage::Open));
        body.push(manage).into()
    }

    fn count_label(&self, entry: &LibraryEntry) -> Count {
        let archived = self.libraries.archived(entry.id());
        match self.libraries.count(entry.id()) {
            Some(count) if archived > 0 => Count::WithArchived { count, archived },
            Some(count) => Count::Documents { count },
            None => Count::Unknown,
        }
    }
}

fn describe(status: &Status) -> State {
    match status {
        Status::Opening => State::Opening,
        Status::Scanning { done, total } => State::Scanning {
            done: *done,
            total: *total,
        },
        Status::Ready { .. } => State::Ready,
        Status::Unavailable { error, .. } => State::UnavailableBecause {
            error: error.clone(),
        },
        Status::Failed(error) => State::FailedBecause {
            error: error.clone(),
        },
    }
}

fn brief(status: &Status) -> State {
    match status {
        Status::Unavailable { .. } => State::Unavailable,
        Status::Failed(_) => State::Failed,
        _ => describe(status),
    }
}

fn is_problem(status: &Status) -> bool {
    matches!(status, Status::Unavailable { .. } | Status::Failed(_))
}
