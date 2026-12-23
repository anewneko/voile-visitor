use iced::widget::{Column, button, column, container, mouse_area, row, rule, text};
use iced::{Center, Element, Fill, mouse};
use voile_core::graph::{Backlink, BrokenLink, BrokenReason};
use voile_core::library::LibraryEntry;

use super::{LinkMessage, links};
use crate::browser::tab::Tab;
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::theme;

const NO_BACKLINKS: &str = "沒有其他文件連到這裡。";
const CHECKING: &str = "查詢中…";
const NO_BROKEN: &str = "沒有斷掉的連結。";

impl Browser {
    pub(in crate::browser) fn backlinks_footer<'a>(
        &'a self,
        tab: &'a Tab,
    ) -> Option<Element<'a, Message>> {
        let registry = self.libraries.registry()?;
        registry.library_of(tab.path())?;
        let shown = self.shown_backlinks(tab.id);
        let found = shown.map(|shown| shown.backlinks.as_ref());
        if let Some(Ok(None)) = found {
            return None;
        }
        let count = match found {
            Some(Ok(Some(list))) => format!("（{}）", list.len()),
            _ => String::new(),
        };
        let marker = if self.links.collapsed { "▶" } else { "▼" };
        let header = button(text(format!("{marker} 反向連結{count}")).size(15))
            .on_press(links(LinkMessage::ToggleBacklinks))
            .padding([4, 0])
            .style(theme::style::text_button);
        let mut section = column![rule::horizontal(1), header].spacing(6);
        if !self.links.collapsed {
            section = section.push(match found {
                None => note(CHECKING),
                Some(Err(problem)) => text(format!("無法查詢反向連結：{problem}"))
                    .size(13)
                    .style(text::danger)
                    .into(),
                Some(Ok(Some(list))) if list.is_empty() => note(NO_BACKLINKS),
                Some(Ok(Some(list))) => backlink_list(list),
                Some(Ok(None)) => return None,
            });
        }
        Some(container(section).padding([24, 0]).width(Fill).into())
    }

    pub(in crate::browser) fn broken_button(&self, entry: &LibraryEntry) -> Element<'_, Message> {
        let id = entry.id();
        let label = match self.broken_result(id) {
            Some(Ok(list)) => format!("斷鏈（{}）", list.len()),
            Some(Err(_)) => "斷鏈（？）".to_owned(),
            None => "斷鏈（…）".to_owned(),
        };
        let expanded = self.links.expanded.contains(id);
        let style = if expanded {
            theme::style::selected_button
        } else {
            theme::style::secondary_button
        };
        button(text(label).size(14))
            .on_press_maybe(
                self.broken_result(id)
                    .map(|_| links(LinkMessage::ToggleBroken(id.clone()))),
            )
            .padding([5, 10])
            .style(style)
            .into()
    }

    pub(in crate::browser) fn broken_section<'a>(
        &'a self,
        entry: &'a LibraryEntry,
    ) -> Option<Element<'a, Message>> {
        let id = entry.id();
        if !self.links.expanded.contains(id) {
            return None;
        }
        let mut list = Column::new().spacing(4);
        if self.is_listing(id) {
            list = list.push(note("更新中…"));
        }
        list = match self.broken_result(id)? {
            Err(problem) => list.push(
                text(format!("無法檢查斷鏈：{problem}"))
                    .size(13)
                    .style(text::danger),
            ),
            Ok(found) if found.is_empty() => list.push(note(NO_BROKEN)),
            Ok(found) => found.iter().enumerate().fold(list, |list, (index, link)| {
                list.push(broken_row(entry, index, link))
            }),
        };
        Some(list.into())
    }
}

fn note(label: &str) -> Element<'_, Message> {
    text(label).size(13).style(faded_text).into()
}

fn backlink_list(list: &[Backlink]) -> Element<'_, Message> {
    let rows = list.iter().enumerate().map(|(index, backlink)| {
        let details = format!("{}　{} 個連結", backlink.document.relative, backlink.count);
        let label = column![
            text(backlink.document.display_title()).size(15),
            text(details).size(12).style(faded_text),
        ]
        .spacing(2);
        button(label)
            .on_press(links(LinkMessage::Backlink(index)))
            .width(Fill)
            .padding([6, 8])
            .style(theme::style::text_button)
            .into()
    });
    Column::with_children(rows).spacing(2).into()
}

fn broken_row<'a>(
    entry: &'a LibraryEntry,
    index: usize,
    link: &'a BrokenLink,
) -> Element<'a, Message> {
    let reason = match link.reason {
        BrokenReason::Missing => "找不到檔案",
        BrokenReason::Anchor => "找不到標題",
    };
    let document: Element<'a, Message> = match &link.title {
        Some(title) => column![
            text(title).size(14),
            text(&link.relative).size(12).style(faded_text),
        ]
        .spacing(2)
        .into(),
        None => text(&link.relative).size(14).into(),
    };
    let content = row![
        document,
        text(format!("→ {}", link.dest)).size(13),
        text(reason).size(12).style(text::danger),
    ]
    .spacing(12)
    .align_y(Center);
    let card = container(content).padding([6, 10]).width(Fill);
    let pick = |background| {
        links(LinkMessage::Broken {
            library: entry.id().clone(),
            index,
            background,
        })
    };
    mouse_area(card)
        .on_press(pick(false))
        .on_middle_press(pick(true))
        .interaction(mouse::Interaction::Pointer)
        .into()
}
