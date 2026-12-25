use iced::Element;
use iced::widget::{column, container, row, text};
use voile_core::delete::{Contents, DeletePlan};

use super::{DeleteForm, DeleteMessage};
use crate::browser::Message;
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::rename::problem_text;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::view::faded_text;
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::delete::{Delete, Inside, Referrers};
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;

pub(in crate::browser) fn delete_view(form: &DeleteForm) -> Element<'_, Message> {
    let name = form.item.name();
    let (title, question) = match form.item {
        TreeItem::Document(_) => (Delete::Document, Delete::DocumentQuestion { name }),
        TreeItem::Folder(_) => (Delete::Folder, Delete::FolderQuestion { name }),
    };
    let folder = form.item.path().parent();
    let mut body = column![
        text(question)
            .size(TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph),
        column![
            text(Common::Folder).size(NOTE_SIZE).style(faded_text),
            text(folder.map_or_else(String::new, |folder| folder.display().to_string()))
                .size(TEXT_SIZE)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(4),
    ]
    .spacing(14);
    match &form.plan {
        Some(plan) => {
            for line in effects(plan) {
                body = body.push(theme::user_text(&line).size(TEXT_SIZE));
            }
        }
        None if form.problem.is_none() => {
            let note = text(Delete::Planning).size(NOTE_SIZE);
            body = body.push(note.style(faded_text));
        }
        None => {}
    }
    body = body.push(text(Delete::Note).size(TEXT_SIZE).style(faded_text));
    if form.running {
        body = body.push(text(Delete::Running).size(NOTE_SIZE).style(faded_text));
    }
    if let Some(problem) = &form.problem {
        body = body.push(
            theme::user_text(problem)
                .size(NOTE_SIZE)
                .style(problem_text),
        );
    }
    let ready = form.plan.is_some() && !form.running;
    let actions = row![
        theme::button(Delete::Submit, Shape::Medium, Kind::Danger)
            .on_press_maybe(ready.then_some(Message::Delete(DeleteMessage::Confirm))),
        theme::button(Common::Cancel, Shape::Medium, Kind::Secondary)
            .on_press(Message::CloseDialog),
    ]
    .spacing(8);
    let body = body.push(actions);
    frame(title, container(body).padding(24), DialogSize::Medium)
}

fn effects(plan: &DeletePlan) -> Vec<Phrase> {
    let mut lines: Vec<Phrase> = plan
        .contents
        .iter()
        .map(|contents| inside(contents).into())
        .collect();
    match &plan.referrers {
        Ok(0) => {}
        Ok(count) if plan.contents.is_some() => {
            lines.push(Referrers::IntoFolder { count: *count }.into());
        }
        Ok(count) => lines.push(Referrers::ToDocument { count: *count }.into()),
        Err(reason) => {
            let error = reason.clone().into();
            lines.push(Referrers::Unknown { error }.into());
        }
    }
    lines
}

fn inside(contents: &Contents) -> Inside {
    let more = contents.incomplete;
    match (contents.documents, contents.others) {
        (0, 0) if more => Inside::NothingSoFar,
        (0, 0) => Inside::Nothing,
        (documents, 0) if more => Inside::DocumentsSoFar { documents },
        (documents, 0) => Inside::Documents { documents },
        (documents, others) if more => Inside::FilesSoFar { documents, others },
        (documents, others) => Inside::Files { documents, others },
    }
}
