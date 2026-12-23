use std::fmt::Write as _;

use iced::widget::{Column, Row, button, column, container, row, text, text_input};
use iced::{Center, Element, Fill};

use super::run::summary;
use super::{Action, Batch, BatchMessage, Outcome, Panel, Pending, batch, tags_input_id};
use crate::browser::search::SearchPage;
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::theme;

const NO_UNDO: &str = "這個操作會直接寫入檔案，無法用 Ctrl+Z 復原。";
const TAG_HELP: &str = "多個標籤以空白、逗號或頓號分開；含空白的標籤用引號包住。";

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
        "全選目前結果",
        has_results.then(|| batch(BatchMessage::SelectAll)),
    );
    let clear = small_button(
        "清除選取",
        (!state.selection.is_empty()).then(|| batch(BatchMessage::Clear)),
    );
    let mut count = format!("已選 {} 份", state.selection.len());
    if outside > 0 {
        let _ = write!(count, "（其中 {outside} 份不在目前結果）");
    }
    row![select_all, clear, text(count).size(13).style(faded_text)]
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
        .push(text("對已選的文件").size(13).style(faded_text))
        .push(small_button("新增標籤…", open(Action::AddTags)))
        .push(small_button("移除標籤…", open(Action::RemoveTags)))
        .push(small_button("歸檔", open(Action::Archive)))
        .push(small_button("取消歸檔", open(Action::Unarchive)))
        .push(small_button("取代文字…", open(Action::Replace)))
        .push(small_button(
            "合併…",
            (idle && state.selection.len() >= 2).then(|| batch(BatchMessage::Merge)),
        ));
    if state.running {
        actions = actions.push(text("處理中…").size(13).style(faded_text));
    }
    actions.wrap().vertical_spacing(6).into()
}

fn tags_panel<'a>(state: &'a Batch, action: Action, input: &'a str) -> Element<'a, Message> {
    let placeholder = if action == Action::AddTags {
        "要新增的標籤，按 Enter"
    } else {
        "要移除的標籤，按 Enter"
    };
    let field = text_input(placeholder, input)
        .id(tags_input_id())
        .on_input(|text| batch(BatchMessage::Input(text)))
        .on_submit(batch(BatchMessage::Submit))
        .size(14)
        .padding([6, 8])
        .style(theme::style::input);
    let submit = button(text(format!("{}…", action.label())).size(13))
        .on_press_maybe((!input.trim().is_empty()).then(|| batch(BatchMessage::Submit)))
        .padding([5, 12])
        .style(theme::style::primary_button);
    let mut panel = column![
        row![theme::focus_ring(field), submit, close_button()]
            .spacing(8)
            .align_y(Center),
        text(TAG_HELP).size(12).style(faded_text),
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
        .push(text("已選文件的標籤").size(12).style(faded_text));
    let tags = state.selection.tags();
    if tags.is_empty() {
        chips = chips.push(text("（沒有標籤）").size(12).style(faded_text));
    }
    for (tag, count) in tags {
        let picked = typed
            .iter()
            .any(|known| voile_core::library::tag_key(known) == voile_core::library::tag_key(&tag));
        chips = chips.push(
            button(text(format!("{tag}（{count}）")).size(12))
                .on_press(batch(BatchMessage::ToggleTag(tag)))
                .padding([3, 8])
                .style(if picked {
                    theme::style::selected_button
                } else {
                    theme::style::secondary_button
                }),
        );
    }
    chips.wrap().vertical_spacing(6).into()
}

fn confirm_card(pending: &Pending, running: bool) -> Element<'_, Message> {
    let mut lines = column![text(pending.question()).size(15), text(NO_UNDO).size(13)].spacing(6);
    if pending.held > 0 {
        lines = lines.push(
            text(format!(
                "其中 {} 份有未存的變更或草稿，會跳過（請先儲存或捨棄）。",
                pending.held
            ))
            .size(13)
            .style(faded_text),
        );
    }
    let ok = button(text("確定").size(13))
        .on_press_maybe((!running).then(|| batch(BatchMessage::Confirm)))
        .padding([5, 16])
        .style(theme::style::primary_button);
    let back = small_button("取消", Some(batch(BatchMessage::Back)));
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
            text(format!("跳過 {name}：{}", skipped.reason))
                .size(12)
                .style(faded_text),
        );
    }
    let close = small_button("關閉", Some(batch(BatchMessage::Dismiss)));
    card(row![lines.width(Fill), close].spacing(8).align_y(Center))
}

pub(super) fn small_button(label: &str, message: Option<Message>) -> Element<'_, Message> {
    button(text(label).size(13))
        .on_press_maybe(message)
        .padding([4, 10])
        .style(theme::style::secondary_button)
        .into()
}

pub(super) fn close_button<'a>() -> Element<'a, Message> {
    small_button("取消", Some(batch(BatchMessage::Close)))
}

pub(super) fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding([10, 14])
        .width(Fill)
        .style(theme::style::card)
        .into()
}
