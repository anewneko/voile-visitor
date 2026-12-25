mod compare;
mod moving;

use iced::widget::{Column, column, container, opaque, row, text};
use iced::{Color, Element, Fill, Theme};
use voile_core::diff::Side;
use voile_core::graph::MovePlan;

use crate::i18n::Phrase;
use crate::i18n::conflict as words;
use crate::render::Zoom;
use crate::theme::{self, Kind, Shape};
pub(crate) use compare::Compare;
use words::Answer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Prompt {
    Close,
    SaveConflict { closing: bool },
    SaveMissing { closing: bool },
    DraftConflict { draft: String },
    Move(Box<MovePlan>),
    Compare(Box<Compare>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    Save,
    KeepDraft,
    Discard,
    KeepMine,
    TakeFile,
    Recreate,
    UseDraft,
    Move,
    Compare,
    Pick(usize, Side),
    PickAll(Side),
    Apply,
    Cancel,
}

struct Card {
    title: Phrase,
    detail: Phrase,
    note: Option<Phrase>,
    choices: Vec<(Answer, Choice)>,
}

impl Prompt {
    pub(crate) fn cancellable(&self) -> bool {
        !matches!(self, Self::DraftConflict { .. })
    }

    fn card(&self, name: &str) -> Option<Card> {
        let name = name.to_owned();
        Some(match self {
            Self::Close => Card {
                title: words::Unsaved::Title { name }.into(),
                detail: words::Unsaved::Detail.into(),
                note: Some(words::Unsaved::Note.into()),
                choices: vec![
                    (Answer::Save, Choice::Save),
                    (Answer::KeepDraft, Choice::KeepDraft),
                    (Answer::Discard, Choice::Discard),
                    (Answer::Cancel, Choice::Cancel),
                ],
            },
            Self::SaveConflict { .. } => Card {
                title: words::Changed::Title.into(),
                detail: words::Changed::Detail { name }.into(),
                note: None,
                choices: vec![
                    (Answer::KeepMine, Choice::KeepMine),
                    (Answer::TakeFile, Choice::TakeFile),
                    (Answer::Compare, Choice::Compare),
                    (Answer::Cancel, Choice::Cancel),
                ],
            },
            Self::SaveMissing { .. } => Card {
                title: words::Gone::Title.into(),
                detail: words::Gone::Detail { name }.into(),
                note: None,
                choices: vec![
                    (Answer::Recreate, Choice::Recreate),
                    (Answer::Cancel, Choice::Cancel),
                ],
            },
            Self::DraftConflict { .. } => Card {
                title: words::StaleDraft::Title.into(),
                detail: words::StaleDraft::Detail { name }.into(),
                note: Some(words::StaleDraft::Note.into()),
                choices: vec![
                    (Answer::UseDraft, Choice::UseDraft),
                    (Answer::DropDraft, Choice::TakeFile),
                    (Answer::Compare, Choice::Compare),
                ],
            },
            Self::Move(plan) => moving::card(plan),
            Self::Compare(_) => return None,
        })
    }
}

pub(crate) fn view<'a>(
    prompt: &'a Prompt,
    name: &str,
    zoom: Zoom,
    narrow: bool,
) -> Element<'a, Choice> {
    if let Prompt::Compare(compare) = prompt {
        return compare::view(compare, name, zoom, narrow);
    }
    prompt
        .card(name)
        .map_or_else(|| column![].into(), card_view)
}

fn card_view<'a>(card: Card) -> Element<'a, Choice> {
    let buttons = card
        .choices
        .into_iter()
        .enumerate()
        .map(|(index, (label, choice))| {
            let kind = match (index, choice) {
                (_, Choice::Discard | Choice::TakeFile) => Kind::Danger,
                (0, choice) if choice != Choice::Cancel => Kind::Primary,
                _ => Kind::Secondary,
            };
            theme::button(label, Shape::Medium, kind)
                .on_press(choice)
                .into()
        });
    let mut body: Column<'a, Choice> = column![
        theme::user_text(&card.title).size(20),
        theme::user_text(&card.detail).size(15),
    ]
    .spacing(12)
    .max_width(560);
    if let Some(note) = card.note {
        body = body.push(theme::user_text(&note).size(13).style(faded_text));
    }
    body = body.push(row(buttons).spacing(8).wrap());
    let dialog = container(body).padding(24).style(theme::style::card_dialog);
    opaque(container(dialog).center(Fill).padding(24).style(backdrop))
}

fn faded_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme::scheme(theme).muted),
    }
}

fn backdrop(_theme: &Theme) -> container::Style {
    container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.35))
}
