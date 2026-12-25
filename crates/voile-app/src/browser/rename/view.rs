use iced::widget::{column, container, row, text, text_input};
use iced::{Element, Fill, Theme};

use super::{RenameForm, RenameMessage, Stage, input_id};
use crate::browser::Message;
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::links::Relocation;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::view::faded_text;
use crate::i18n::List;
use crate::i18n::common::Common;
use crate::i18n::rename::Rename;
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;
const LISTED: usize = 5;

pub(in crate::browser) fn rename_view(form: &RenameForm) -> Element<'_, Message> {
    let (title, placeholder, note) = match form.item {
        TreeItem::Document(_) => (Rename::Document, Rename::DocumentName, Rename::DocumentNote),
        TreeItem::Folder(_) => (Rename::Folder, Rename::FolderName, Rename::FolderNote),
    };
    let input = text_input(&placeholder.to_string(), &form.name)
        .id(input_id())
        .on_input(|name| Message::Rename(RenameMessage::Name(name)))
        .on_submit(Message::Rename(RenameMessage::Submit))
        .size(TEXT_SIZE)
        .padding([5, 8])
        .style(theme::style::input);
    let note: Element<'_, Message> = match (&form.problem, &form.stage) {
        (Some(problem), _) => theme::user_text(problem)
            .size(NOTE_SIZE)
            .style(problem_text)
            .into(),
        (None, Stage::Confirming(plan)) => effect(plan),
        (None, Stage::Planning(_)) => faded(Rename::Planning),
        (None, Stage::Running) => faded(Rename::Running),
        (None, Stage::Naming) => faded(note),
    };
    let (label, action) = match form.stage {
        Stage::Confirming(_) => (Rename::Confirm, Some(RenameMessage::Confirm)),
        Stage::Naming => (Rename::Submit, Some(RenameMessage::Submit)),
        Stage::Planning(_) | Stage::Running => (Rename::Submit, None),
    };
    let actions = row![
        theme::button(label, Shape::Medium, Kind::Primary)
            .on_press_maybe(action.map(Message::Rename)),
        theme::button(Common::Cancel, Shape::Medium, Kind::Secondary)
            .on_press(Message::CloseDialog),
    ]
    .spacing(8);
    let folder = form.item.path().parent();
    let place = column![
        text(Common::Folder).size(NOTE_SIZE).style(faded_text),
        text(folder.map_or_else(String::new, |folder| folder.display().to_string()))
            .size(TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph),
    ]
    .spacing(4);
    let body = column![
        place,
        theme::focus_ring(input),
        container(note).width(Fill),
        actions,
    ]
    .spacing(14);
    frame(title, container(body).padding(24), DialogSize::Medium)
}

fn faded<'a>(note: Rename) -> Element<'a, Message> {
    text(note).size(NOTE_SIZE).style(faded_text).into()
}

fn effect(plan: &Relocation) -> Element<'_, Message> {
    let (documents, links) = plan.totals();
    let mut notes = column![].spacing(6);
    if documents > 0 {
        let line = Rename::Effect { documents, links };
        notes = notes.push(text(line).size(TEXT_SIZE));
    }
    let unreadable = plan.unreadable();
    if !unreadable.is_empty() {
        let mut names: Vec<String> = unreadable
            .iter()
            .take(LISTED)
            .map(|(path, _)| path.display().to_string())
            .collect();
        if unreadable.len() > LISTED {
            names.push("…".to_owned());
        }
        let line = Rename::Unreadable {
            count: unreadable.len(),
            names: List(names),
        };
        notes = notes.push(
            text(line)
                .size(NOTE_SIZE)
                .wrapping(text::Wrapping::WordOrGlyph),
        );
    }
    notes.into()
}

pub(in crate::browser) fn problem_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme::scheme(theme).danger),
    }
}
