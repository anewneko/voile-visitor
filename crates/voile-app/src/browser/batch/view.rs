use iced::widget::{Column, Row, column, container, row, text, text_input};
use iced::{Center, Element, Fill};

use super::run::summary;
use super::{Action, Batch, BatchMessage, Outcome, Panel, Pending, batch, tags_input_id};
use crate::browser::search::SearchPage;
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::i18n::batch::{self as words, Confirm};
use crate::i18n::common::Common;
use crate::theme::{self, Kind, Shape};

impl Browser {
    pub(in crate::browser) fn batch_view<'a>(
        &'a self,
        page: &'a SearchPage,
    ) -> Option<Element<'a, Message>> {
        let state = &page.batch;
        let shown = page
            .results
            .as_ref()
            .filter(|results| !results.hits.is_empty());
        if shown.is_none() && state.selection.is_empty() && state.outcome.is_none() {
            return None;
        }
        let mut body = Column::new().spacing(10);
        if let Some(outcome) = &state.outcome {
            body = body.push(outcome_card(state, outcome));
        }
        let outside = shown.map_or(state.selection.len(), |results| {
            state
                .selection
                .outside(results.hits.iter().map(|hit| &hit.document))
        });
        body = body.push(selection_row(state, shown.is_some(), outside));
        if state.selection.is_empty() {
            return Some(body.into());
        }
        body = body.push(action_row(state));
        if let Some(pending) = &state.pending {
            body = body.push(confirm_card(pending, state.running));
        } else {
            match &state.panel {
                Panel::Closed => {}
                Panel::Tags { action, input } => {
                    body = body.push(tags_panel(state, *action, input));
                }
                Panel::Replace(replace) => body = body.push(self.replace_panel(state, replace)),
            }
        }
        Some(body.into())
    }
}

fn selection_row(state: &Batch, has_results: bool, outside: usize) -> Element<'_, Message> {
    let select_all = small_button(
        words::Panel::SelectAll,
        has_results.then(|| batch(BatchMessage::SelectAll)),
    );
    let clear = small_button(
        words::Panel::Clear,
        (!state.selection.is_empty()).then(|| batch(BatchMessage::Clear)),
    );
    let count = state.selection.len();
    let selected = if outside > 0 {
        words::Panel::SelectedOutside { count, outside }
    } else {
        words::Panel::Selected { count }
    };
    row![select_all, clear, text(selected).size(13).style(faded_text)]
        .spacing(8)
        .align_y(Center)
        .into()
}

fn action_row(state: &Batch) -> Element<'_, Message> {
    let idle = !state.running;
    let open = |action| idle.then(|| batch(BatchMessage::Open(action)));
    let mut actions = Row::new()
        .spacing(6)
        .align_y(Center)
        .push(text(words::Panel::Actions).size(13).style(faded_text))
        .push(small_button(words::Panel::AddTags, open(Action::AddTags)))
        .push(small_button(
            words::Panel::RemoveTags,
            open(Action::RemoveTags),
        ))
        .push(small_button(words::Panel::Archive, open(Action::Archive)))
        .push(small_button(
            words::Panel::Unarchive,
            open(Action::Unarchive),
        ))
        .push(small_button(words::Panel::Replace, open(Action::Replace)))
        .push(small_button(
            words::Panel::Merge,
            (idle && state.selection.len() >= 2).then(|| batch(BatchMessage::Merge)),
        ));
    if state.running {
        actions = actions.push(text(words::Panel::Running).size(13).style(faded_text));
    }
    actions.wrap().vertical_spacing(6).into()
}

fn tags_panel<'a>(state: &'a Batch, action: Action, input: &'a str) -> Element<'a, Message> {
    let (placeholder, submit) = if action == Action::AddTags {
        (words::Panel::AddTagsInput, words::Panel::AddTags)
    } else {
        (words::Panel::RemoveTagsInput, words::Panel::RemoveTags)
    };
    let field = text_input(&placeholder.to_string(), input)
        .id(tags_input_id())
        .on_input(|text| batch(BatchMessage::Input(text)))
        .on_submit(batch(BatchMessage::Submit))
        .size(14)
        .padding([6, 8])
        .style(theme::style::input);
    let submit = theme::button(submit, Shape::Small, Kind::Primary)
        .on_press_maybe((!input.trim().is_empty()).then(|| batch(BatchMessage::Submit)));
    let mut panel = column![
        row![theme::focus_ring(field), submit, close_button()]
            .spacing(8)
            .align_y(Center),
        text(words::Panel::TagsNote).size(12).style(faded_text),
    ]
    .spacing(8);
    if action == Action::RemoveTags {
        panel = panel.push(existing_tags(state, input));
    }
    card(panel)
}

fn existing_tags<'a>(state: &'a Batch, input: &str) -> Element<'a, Message> {
    let typed = voile_core::tags::split_tags(input);
    let mut chips = Row::new()
        .spacing(6)
        .align_y(Center)
        .push(text(words::Panel::ExistingTags).size(12).style(faded_text));
    let tags = state.selection.tags();
    if tags.is_empty() {
        chips = chips.push(text(words::Panel::NoTags).size(12).style(faded_text));
    }
    for (tag, count) in tags {
        let picked = typed
            .iter()
            .any(|known| voile_core::library::tag_key(known) == voile_core::library::tag_key(&tag));
        let label = words::Panel::Tag {
            tag: tag.clone(),
            count,
        };
        chips = chips.push(
            theme::button(label, Shape::Chip, Kind::chosen(picked))
                .on_press(batch(BatchMessage::ToggleTag(tag))),
        );
    }
    chips.wrap().vertical_spacing(6).into()
}

fn confirm_card(pending: &Pending, running: bool) -> Element<'_, Message> {
    let mut lines = column![
        theme::user_text(pending.question()).size(15),
        text(Confirm::NoUndo).size(13)
    ]
    .spacing(6);
    if pending.held > 0 {
        lines = lines.push(
            text(Confirm::Held {
                count: pending.held,
            })
            .size(13)
            .style(faded_text),
        );
    }
    let ok = theme::button(Confirm::Submit, Shape::Small, Kind::Primary)
        .on_press_maybe((!running).then(|| batch(BatchMessage::Confirm)));
    let back = small_button(Common::Cancel, Some(batch(BatchMessage::Back)));
    card(lines.push(row![ok, back].spacing(8)))
}

fn outcome_card<'a>(state: &'a Batch, outcome: &'a Outcome) -> Element<'a, Message> {
    let mut lines = Column::new()
        .spacing(4)
        .push(text(summary(outcome.action, &outcome.report)).size(14));
    for skipped in &outcome.report.skipped {
        let name = state.selection.get(&skipped.path).map_or_else(
            || skipped.path.display().to_string(),
            |document| document.relative.clone(),
        );
        lines = lines.push(
            theme::user_text(words::Outcome::SkippedDocument {
                name,
                reason: skipped.reason.clone().into(),
            })
            .size(12)
            .style(faded_text),
        );
    }
    let close = small_button(words::Outcome::Dismiss, Some(batch(BatchMessage::Dismiss)));
    card(row![lines.width(Fill), close].spacing(8).align_y(Center))
}

pub(super) fn small_button<'a>(
    label: impl text::IntoFragment<'a>,
    message: Option<Message>,
) -> Element<'a, Message> {
    theme::button(label, Shape::Small, Kind::Secondary)
        .on_press_maybe(message)
        .into()
}

pub(super) fn close_button<'a>() -> Element<'a, Message> {
    small_button(Common::Cancel, Some(batch(BatchMessage::Close)))
}

pub(super) fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding([10, 14])
        .width(Fill)
        .style(theme::style::card)
        .into()
}
