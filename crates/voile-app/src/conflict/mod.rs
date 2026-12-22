mod compare;
mod moving;

use iced::widget::{Column, button, column, container, opaque, row, text};
use iced::{Color, Element, Fill, Theme, border};
use voile_core::diff::Side;
use voile_core::graph::MovePlan;

use crate::theme;
pub(crate) use compare::Compare;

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
    title: String,
    detail: String,
    note: Option<String>,
    choices: Vec<(&'static str, Choice)>,
}

impl Prompt {
    pub(crate) fn cancellable(&self) -> bool {
        !matches!(self, Self::DraftConflict { .. })
    }

    fn card(&self, name: &str) -> Option<Card> {
        Some(match self {
            Self::Close => Card {
                title: format!("「{name}」有未存的變更"),
                detail: "關閉前要怎麼處理？".to_owned(),
                note: Some("保留草稿：下次開啟這個檔案時還原。捨棄：未存的變更會消失。".to_owned()),
                choices: vec![
                    ("存檔", Choice::Save),
                    ("保留草稿", Choice::KeepDraft),
                    ("捨棄", Choice::Discard),
                    ("取消", Choice::Cancel),
                ],
            },
            Self::SaveConflict { .. } => Card {
                title: "檔案在你編輯期間被修改過".to_owned(),
                detail: format!("「{name}」已被其他程式（例如 AI）修改。要保留哪一份？"),
                note: None,
                choices: vec![
                    ("保留我的（覆蓋檔案）", Choice::KeepMine),
                    ("採用檔案的（捨棄我的編輯）", Choice::TakeFile),
                    ("比對…", Choice::Compare),
                    ("取消", Choice::Cancel),
                ],
            },
            Self::SaveMissing { .. } => Card {
                title: "檔案已不存在".to_owned(),
                detail: format!("「{name}」可能已被移動、改名或刪除。"),
                note: None,
                choices: vec![
                    ("在原路徑重新建立", Choice::Recreate),
                    ("取消", Choice::Cancel),
                ],
            },
            Self::DraftConflict { .. } => Card {
                title: "上次未存的編輯與檔案不符".to_owned(),
                detail: format!("「{name}」在你上次編輯後被其他程式修改過。"),
                note: Some("目前顯示的是檔案現在的內容，選擇之前不能編輯。".to_owned()),
                choices: vec![
                    ("使用我的草稿", Choice::UseDraft),
                    ("採用檔案的（刪除草稿）", Choice::TakeFile),
                    ("比對…", Choice::Compare),
                ],
            },
            Self::Move(plan) => moving::card(plan),
            Self::Compare(_) => return None,
        })
    }
}

pub(crate) fn view<'a>(prompt: &'a Prompt, name: &str) -> Element<'a, Choice> {
    if let Prompt::Compare(compare) = prompt {
        return compare::view(compare, name);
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
            let style = match (index, choice) {
                (_, Choice::Cancel) => theme::style::secondary_button,
                (0, _) => theme::style::primary_button,
                _ => theme::style::secondary_button,
            };
            button(text(label).size(14))
                .on_press(choice)
                .padding([6, 14])
                .style(style)
                .into()
        });
    let mut body: Column<'a, Choice> =
        column![text(card.title).size(20), text(card.detail).size(15),]
            .spacing(12)
            .max_width(560);
    if let Some(note) = card.note {
        body = body.push(text(note).size(13).style(faded_text));
    }
    body = body.push(row(buttons).spacing(8).wrap());
    let dialog = container(body).padding(24).style(card_style);
    opaque(container(dialog).center(Fill).padding(24).style(backdrop))
}

fn faded_text(theme: &Theme) -> text::Style {
    let base = theme.extended_palette().background.base.text;
    text::Style {
        color: Some(Color { a: 0.7, ..base }),
    }
}

fn card_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style::default()
        .background(palette.background.base.color)
        .color(palette.background.base.text)
        .border(
            border::rounded(10)
                .color(palette.background.strong.color)
                .width(1),
        )
        .shadow(iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        })
}

fn backdrop(_theme: &Theme) -> container::Style {
    container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.35))
}
