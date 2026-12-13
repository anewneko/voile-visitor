use iced::font::Weight;
use iced::widget::text::Span;
use iced::widget::{
    Column, Row, button, column, container, mouse_area, rich_text, row, scrollable, span, text,
    text_input,
};
use iced::{Center, Color, Element, Fill, Font, mouse};
use voile_core::search::{SearchHit, SearchResults, Snippet};
use voile_core::watch::same_path;

use super::{SearchMessage, SearchPage};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::render::DEFAULT_FONT;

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
            .padding(8);
        let go = button(text("搜尋"))
            .on_press(search(SearchMessage::Submit))
            .padding([7, 16]);
        let mut body = column![row![input, go].spacing(8).align_y(Center)]
            .spacing(14)
            .max_width(860);
        if let Some(scopes) = self.scope_row(page) {
            body = body.push(scopes);
        }
        if let Some(filters) = filter_row(page) {
            body = body.push(filters);
        }
        body = body.push(text(summary(page)).size(14).style(faded_text));
        if let Some(results) = &page.results {
            body = body.push(self.result_list(results));
        }
        scrollable(container(body).padding(24).center_x(Fill))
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

    fn result_list<'a>(&'a self, results: &'a SearchResults) -> Element<'a, Message> {
        let accent = self.theme().extended_palette().primary.strong.color;
        let mut list = Column::new().spacing(8);
        for (entry, problem) in &results.problems {
            list = list.push(
                text(format!("書庫「{}」無法搜尋：{problem}", entry.name()))
                    .size(13)
                    .style(text::danger),
            );
        }
        for (index, hit) in results.hits.iter().enumerate() {
            list = list.push(result_card(index, hit, accent));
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
    button(text(label).size(13))
        .on_press(search(SearchMessage::Scope(library)))
        .padding([4, 10])
        .style(if selected {
            button::primary
        } else {
            button::secondary
        })
        .into()
}

fn filter_row(page: &SearchPage) -> Option<Element<'_, Message>> {
    if page.tags.is_empty() {
        return None;
    }
    Some(
        text(format!("標籤：{}", page.tags.join("、")))
            .size(13)
            .into(),
    )
}

fn summary(page: &SearchPage) -> String {
    let text = page.text.trim();
    match &page.results {
        None if page.is_searching() => "搜尋中…".to_owned(),
        None => HELP.to_owned(),
        Some(results) if results.total == 0 && results.problems.is_empty() => {
            format!("沒有找到包含「{text}」的文件。")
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

fn result_card(index: usize, hit: &SearchHit, accent: Color) -> Element<'_, Message> {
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
    let card = column![
        head,
        text(details.join("　")).size(12).style(faded_text),
        rich_text(snippet_spans(&hit.snippet, accent)).size(14),
    ]
    .spacing(4);
    let card = container(card)
        .padding([10, 14])
        .width(Fill)
        .style(container::bordered_box);
    mouse_area(card)
        .on_press(search(SearchMessage::Pick {
            index,
            background: false,
        }))
        .on_middle_press(search(SearchMessage::Pick {
            index,
            background: true,
        }))
        .interaction(mouse::Interaction::Pointer)
        .into()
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
