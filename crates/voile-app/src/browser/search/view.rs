use iced::font::Weight;
use iced::widget::text::Span;
use iced::widget::{
    Column, Row, button, checkbox, column, combo_box, container, mouse_area, rich_text, row,
    scrollable, span, text, text_input,
};
use iced::{Center, Color, Element, Fill, Font, mouse};
use voile_core::search::{SearchHit, SearchResults, Snippet};
use voile_core::watch::same_path;

use super::dialog::results_id;
use super::{SearchMessage, SearchPage};
use crate::browser::batch::BatchMessage;
use crate::browser::tagging::badge;
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::render::{self, DEFAULT_FONT};
use crate::theme;

const HELP: &str = "輸入詞後按 Enter。多個詞以空白分開，文件要包含全部的詞；含空白的詞用引號包住。\
                    在網址列輸入不是路徑的文字，或以「?」開頭，也會在這裡搜尋。";
const MARK_FONT: Font = Font {
    weight: Weight::Bold,
    ..DEFAULT_FONT
};

fn search(message: SearchMessage) -> Message {
    Message::Search(message)
}

impl Browser {
    pub(in crate::browser) fn search_view<'a>(
        &'a self,
        page: &'a SearchPage,
    ) -> Element<'a, Message> {
        let input = text_input("輸入要搜尋的詞，按 Enter", &page.input)
            .on_input(|text| search(SearchMessage::Input(text)))
            .on_submit(search(SearchMessage::Submit))
            .size(16)
            .padding(8)
            .style(theme::style::input);
        let go = button(text("搜尋"))
            .on_press(search(SearchMessage::Submit))
            .padding([7, 16])
            .style(theme::style::primary_button);
        let mut body = column![
            row![theme::focus_ring(input), go]
                .spacing(8)
                .align_y(Center)
        ]
        .spacing(14)
        .max_width(860);
        if let Some(scopes) = self.scope_row(page) {
            body = body.push(scopes);
        }
        body = body.push(self.filter_row(page));
        body = body.push(text(summary(page)).size(14).style(faded_text));
        if let Some(batch) = self.batch_view(page) {
            body = body.push(batch);
        }
        if let Some(results) = &page.results {
            body = body.push(self.result_list(page, results));
        }
        scrollable(container(body).padding(24).center_x(Fill))
            .id(results_id())
            .on_scroll(|viewport| search(SearchMessage::Scrolled(viewport.absolute_offset().y)))
            .height(Fill)
            .into()
    }

    fn scope_row<'a>(&'a self, page: &'a SearchPage) -> Option<Element<'a, Message>> {
        let entries = self.libraries.entries();
        if entries.len() < 2 {
            return None;
        }
        let chosen = page
            .library
            .as_deref()
            .filter(|root| entries.iter().any(|entry| same_path(entry.root(), root)));
        let mut scopes = Row::new()
            .spacing(6)
            .align_y(Center)
            .push(text("範圍").size(13).style(faded_text))
            .push(scope_button("全部".to_owned(), chosen.is_none(), None));
        for entry in entries {
            let selected = chosen.is_some_and(|root| same_path(entry.root(), root));
            scopes = scopes.push(scope_button(
                entry.name(),
                selected,
                Some(entry.root().to_path_buf()),
            ));
        }
        Some(scopes.into())
    }

    fn filter_row<'a>(&'a self, page: &'a SearchPage) -> Element<'a, Message> {
        let mut filters = Row::new()
            .spacing(6)
            .align_y(Center)
            .push(text("標籤").size(13).style(faded_text));
        for tag in &page.tags {
            filters = filters.push(
                button(text(format!("{tag} ×")).size(13))
                    .on_press(search(SearchMessage::RemoveTag(tag.clone())))
                    .padding([4, 10])
                    .style(theme::style::primary_button),
            );
        }
        let add = combo_box(self.tagging.options(), "新增標籤…", None, |option| {
            search(SearchMessage::AddTag(option.name))
        })
        .size(13.0)
        .padding([4, 8])
        .width(200)
        .input_style(theme::style::input);
        let archived = checkbox(page.include_archived)
            .label("包含已歸檔")
            .on_toggle(|include| search(SearchMessage::IncludeArchived(include)))
            .text_size(13);
        filters
            .push(theme::focus_ring(add))
            .push(archived)
            .wrap()
            .vertical_spacing(6)
            .into()
    }

    fn result_list<'a>(
        &'a self,
        page: &'a SearchPage,
        results: &'a SearchResults,
    ) -> Element<'a, Message> {
        let accent = render::Colors::from_theme(&self.theme()).emphasis;
        let mut list = Column::new().spacing(8);
        for (entry, problem) in &results.problems {
            list = list.push(
                text(format!("書庫「{}」無法搜尋：{problem}", entry.name()))
                    .size(13)
                    .style(text::danger),
            );
        }
        for (index, hit) in results.hits.iter().enumerate() {
            let checked = page.batch.selection.contains(&hit.document.path);
            list = list.push(result_card(index, hit, accent, checked));
        }
        if results.total > results.hits.len() {
            list = list.push(
                text(format!(
                    "只列出分數最高的 {} 份；請加上更多詞縮小範圍。",
                    results.hits.len()
                ))
                .size(13)
                .style(faded_text),
            );
        }
        list.into()
    }
}

fn scope_button<'a>(
    label: String,
    selected: bool,
    library: Option<std::path::PathBuf>,
) -> Element<'a, Message> {
    let font = if selected {
        render::ui_bold_font()
    } else {
        render::ui_font()
    };
    button(text(label).size(13).font(font))
        .on_press(search(SearchMessage::Scope(library)))
        .padding([4, 10])
        .style(if selected {
            theme::style::selected_button
        } else {
            theme::style::secondary_button
        })
        .into()
}

fn summary(page: &SearchPage) -> String {
    let text = page.text.trim();
    match &page.results {
        None if page.is_searching() => "搜尋中…".to_owned(),
        None => HELP.to_owned(),
        Some(results) if results.total == 0 && results.problems.is_empty() => {
            if text.is_empty() {
                "沒有找到符合這些標籤的文件。".to_owned()
            } else {
                format!("沒有找到包含「{text}」的文件。")
            }
        }
        Some(results) => {
            let found = format!("找到 {} 份文件", results.total);
            if page.is_searching() {
                format!("{found}（更新中…）")
            } else {
                found
            }
        }
    }
}

fn result_card(
    index: usize,
    hit: &SearchHit,
    accent: Color,
    checked: bool,
) -> Element<'_, Message> {
    let head = row![
        text(hit.document.display_title()).size(17),
        text(hit.library.name()).size(12).style(faded_text),
    ]
    .spacing(10)
    .align_y(Center);
    let mut details = vec![hit.document.relative.clone()];
    if !hit.section.is_empty() {
        details.push(format!("在「{}」", hit.section.join(" › ")));
    }
    if hit.matches > 0 {
        details.push(format!("命中 {} 處", hit.matches));
    }
    let mut card = column![head, text(details.join("　")).size(12).style(faded_text)].spacing(4);
    if let Some(labels) = labels(hit) {
        card = card.push(labels);
    }
    let card = card.push(rich_text(snippet_spans(&hit.snippet, accent)).size(14));
    let card = container(card)
        .padding([10, 14])
        .width(Fill)
        .style(theme::style::card);
    let card = mouse_area(card)
        .on_press(search(SearchMessage::Pick {
            index,
            background: false,
        }))
        .on_middle_press(search(SearchMessage::Pick {
            index,
            background: true,
        }))
        .interaction(mouse::Interaction::Pointer);
    let pick = checkbox(checked).on_toggle(move |selected| {
        search(SearchMessage::Batch(BatchMessage::Check(index, selected)))
    });
    row![pick, card].spacing(8).align_y(Center).into()
}

fn labels(hit: &SearchHit) -> Option<Element<'_, Message>> {
    let document = &hit.document;
    if document.tags.is_empty() && !document.archived {
        return None;
    }
    let mut labels = Row::new().spacing(8).align_y(Center);
    if document.archived {
        labels = labels.push(badge("已歸檔"));
    }
    if !document.tags.is_empty() {
        labels = labels.push(
            text(format!("標籤：{}", document.tags.join("、")))
                .size(12)
                .style(faded_text),
        );
    }
    Some(labels.into())
}

fn snippet_spans(snippet: &Snippet, accent: Color) -> Vec<Span<'_, ()>> {
    let text = snippet.text.as_str();
    let mut spans = Vec::with_capacity(snippet.marks.len() * 2 + 1);
    let mut at = 0;
    for mark in &snippet.marks {
        let (Some(before), Some(marked)) = (text.get(at..mark.start), text.get(mark.clone()))
        else {
            continue;
        };
        if !before.is_empty() {
            spans.push(span(before));
        }
        spans.push(span(marked).font(MARK_FONT).color(accent));
        at = mark.end;
    }
    if let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        spans.push(span(rest));
    }
    spans
}
