use iced::widget::{Column, checkbox, column, container, row, text};
use iced::{Center, Element, Fill};
use voile_core::graph::{RepairOptions, Replacement};

use super::review::{Review, Row};
use super::view::{TEXT_SIZE, faded, label, listed, lost_target};
use super::{RepairMessage, repairing};
use crate::browser::Message;
use crate::browser::view::faded_text;
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::repair::{Confirm, Creation, Outcome};
use crate::theme;

pub(super) fn confirm_view<'a>(
    options: &'a RepairOptions,
    review: &'a Review,
) -> Element<'a, Message> {
    let plan = &review.plan;
    let chosen = match &plan.replacement {
        Replacement::Document(path) => plan
            .library
            .relative(path)
            .unwrap_or_else(|| path.display().to_string()),
        Replacement::Heading(anchor) => format!("#{anchor}"),
    };
    let target = lost_target(Some(&options.library), &options.target);
    let (documents, links, lost) = review.totals();
    let mut content = column![
        column![label(target), label(Confirm::Replacement { name: chosen })].spacing(4),
        label(Confirm::Effect { documents, links }),
    ]
    .spacing(12);
    if review.rows.is_empty() {
        content = content.push(faded(Confirm::Nothing));
    } else {
        let rows = review.rows.iter().enumerate().map(document_row);
        content = content.push(listed(rows.collect()));
    }
    if lost > 0 {
        content = content.push(label(Confirm::HeadingsLost { count: lost }));
    }
    let warnings = review.warnings();
    if !warnings.is_empty() {
        content = content.push(notes(Confirm::LeftOut, &warnings));
    }
    content.push(faded(Confirm::NoUndo)).into()
}

fn document_row((index, item): (usize, &Row)) -> Element<'_, Message> {
    let edit = &item.edit;
    let title = edit.title.as_deref().unwrap_or(&edit.relative);
    let name = column![
        theme::user_text(title).size(TEXT_SIZE),
        text(&edit.relative)
            .size(12)
            .wrapping(text::Wrapping::WordOrGlyph)
            .style(faded_text),
    ]
    .spacing(2);
    let pick = checkbox(item.include)
        .on_toggle(move |include| repairing(RepairMessage::Include(index, include)));
    let count = text(Confirm::Links {
        count: edit.edit.rewrite.count,
    })
    .size(12)
    .style(faded_text);
    container(
        row![pick, container(name).width(Fill), count]
            .spacing(10)
            .align_y(Center),
    )
    .padding([6, 8])
    .into()
}

pub(super) fn create_view(options: &RepairOptions) -> Element<'_, Message> {
    let mut content = column![label(Creation::Document)].spacing(12);
    if let Some(Ok(creation)) = &options.creation {
        content = content.push(faded(creation.path.display().to_string()));
        if !creation.folders.is_empty() {
            let folders = creation
                .folders
                .iter()
                .map(|folder| faded(folder.display().to_string()));
            content = content.push(
                column![
                    label(Creation::Folders),
                    Column::with_children(folders).spacing(4),
                ]
                .spacing(6),
            );
        }
    }
    if options.anchored > 0 {
        content = content.push(label(Creation::HeadingsLost {
            count: options.anchored,
        }));
    }
    content.push(faded(Creation::NoUndo)).into()
}

pub(super) fn finished_view<'a>(summary: &Phrase, lines: &[Phrase]) -> Element<'a, Message> {
    column![label(summary), notes(Outcome::LeftOut, lines)]
        .spacing(12)
        .into()
}

fn notes<'a>(title: impl text::IntoFragment<'a>, lines: &[Phrase]) -> Element<'a, Message> {
    let lines = lines
        .iter()
        .map(|line| faded(Common::Bullet { line: line.clone() }));
    column![label(title), listed(lines.collect())]
        .spacing(6)
        .into()
}
