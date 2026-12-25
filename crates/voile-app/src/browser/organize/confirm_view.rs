use std::path::Path;

use iced::Element;
use iced::widget::{Column, column, row, text};
use voile_core::organize::{Operation, Reorganization, Role, Warning};

use super::form::Organize;
use super::view::{TEXT_SIZE, action, heading, label};
use super::{OrganizeMessage, organizing};
use crate::browser::Message;
use crate::browser::view::faded_text;
use crate::i18n::List;
use crate::i18n::common::Common;
use crate::i18n::organize::{self as words, Confirm, Effect};

pub(super) fn confirm<'a>(
    organize: &'a Organize,
    plan: &'a Reorganization,
) -> Element<'a, Message> {
    let shown = |path: &Path| {
        path.strip_prefix(&organize.root).map_or_else(
            |_| path.display().to_string(),
            |relative| relative.to_string_lossy().replace('\\', "/"),
        )
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for change in &plan.changes {
        let what = match change.role {
            Role::Created => Effect::Created,
            Role::Receives(blocks) => Effect::Receives { blocks },
            Role::Gives(blocks) => Effect::Gives { blocks },
            Role::Lists(sections) => Effect::Lists { sections },
            Role::Absorbs(documents) => Effect::Absorbs { documents },
            Role::Redirect => Effect::Redirect,
            Role::Deleted => Effect::Deleted,
        };
        let (path, links) = (shown(&change.path), change.links);
        rows.push(label(if links > 0 {
            Confirm::ChangeAndRelink { path, what, links }
        } else {
            Confirm::Change { path, what }
        }));
    }
    for edit in &plan.others {
        rows.push(label(Confirm::Change {
            path: shown(&edit.path),
            what: Effect::Relinked {
                links: edit.rewrite.count,
            },
        }));
    }
    let (link_total, document_total) = plan.link_totals();
    let mut notes: Vec<Element<'a, Message>> = plan
        .warnings
        .iter()
        .map(|warning| label(warning_text(warning, &shown)))
        .collect();
    notes.extend(plan.unreadable.iter().map(|(path, reason)| {
        label(Confirm::Unreadable {
            path: shown(path),
            reason: reason.clone().into(),
        })
    }));
    let verb = match plan.operation {
        Operation::Move { .. } => Confirm::Move,
        Operation::Split { .. } => Confirm::Split,
        Operation::Merge { .. } => Confirm::Merge,
    };
    let mut body = column![
        heading(Confirm::Changes),
        Column::with_children(rows).spacing(4),
    ]
    .spacing(10);
    if link_total > 0 {
        body = body.push(label(Confirm::Total {
            documents: document_total,
            links: link_total,
        }));
    }
    if !notes.is_empty() {
        body = body
            .push(heading(Confirm::Warnings))
            .push(Column::with_children(notes).spacing(4));
    }
    body.push(text(Confirm::NoUndo).size(TEXT_SIZE).style(faded_text))
        .push(
            row![
                action(verb, Some(organizing(OrganizeMessage::Run)), true),
                action(
                    words::Organize::Back,
                    Some(organizing(OrganizeMessage::Back)),
                    false
                ),
                action(Common::Cancel, Some(Message::CloseDialog), false),
            ]
            .spacing(8),
        )
        .into()
}

fn warning_text(warning: &Warning, shown: &impl Fn(&Path) -> String) -> words::Warning {
    match warning {
        Warning::Dangling { path, labels } => {
            let labels = labels.iter().map(|label| format!("[{label}]")).collect();
            words::Warning::Dangling {
                path: shown(path),
                labels: List(labels),
            }
        }
        Warning::DroppedFields { path, fields } => words::Warning::DroppedFields {
            path: shown(path),
            fields: List(fields.clone()),
        },
        Warning::TagsNotMerged { reason } => words::Warning::TagsNotMerged {
            reason: reason.clone().into(),
        },
        Warning::LowestLevel { path } => words::Warning::LowestLevel { path: shown(path) },
        Warning::UnknownAnchors { path, dests } => words::Warning::UnknownAnchors {
            path: shown(path),
            dests: List(dests.clone()),
        },
    }
}
