use iced::widget::{Row, button, column, container, row, text, text_input, tooltip};
use iced::{Center, Element, Fill};

use super::{TagMessage, input_id};
use crate::browser::tab::Tab;
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::theme;

const SIZE: f32 = 13.0;
const FILTER_HINT: &str = "用這個標籤搜尋書庫";
const INPUT_HINT: &str =
    "輸入標籤後按 Enter；可用逗號或空白一次新增多個，含空白的標籤用引號包起來（\"to read\"）";
const ARCHIVE_HINT: &str =
    "在 frontmatter 加上 archived: true；歸檔的文件預設不出現在搜尋與標籤列表";
const UNARCHIVE_HINT: &str = "拿掉 frontmatter 的 archived，讓文件回到搜尋與標籤列表";

fn tagging(message: TagMessage) -> Message {
    Message::Tagging(message)
}

impl Browser {
    pub(in crate::browser) fn tag_bar<'a>(
        &self,
        tab: &'a Tab,
        focused: bool,
    ) -> Option<Element<'a, Message>> {
        let target = self.tag_target(tab)?;
        let enabled = target.enabled;
        let when = |message: TagMessage| enabled.then_some(tagging(message));
        let mut items = Row::new()
            .spacing(6)
            .align_y(Center)
            .push(text("標籤").size(SIZE).style(faded_text));
        if target.metadata.archived {
            items = items.push(badge("已歸檔"));
        }
        for tag in target.metadata.tags {
            items = items.push(chip(
                tag.clone(),
                when(TagMessage::Filter(tag.clone())),
                when(TagMessage::Remove(tag)),
            ));
        }
        let input = text_input("新增標籤…", target.input)
            .id(input_id(focused))
            .on_input_maybe(enabled.then_some(|text| tagging(TagMessage::Input(text))))
            .on_submit_maybe(when(TagMessage::Submit))
            .size(SIZE)
            .padding([3, 6])
            .width(160)
            .style(theme::style::input);
        items = items.push(tooltip(
            theme::focus_ring(input),
            hint(INPUT_HINT),
            tooltip::Position::Bottom,
        ));
        let (label, tip) = if target.metadata.archived {
            ("取消歸檔", UNARCHIVE_HINT)
        } else {
            ("歸檔", ARCHIVE_HINT)
        };
        let archive = button(text(label).size(SIZE))
            .on_press_maybe(when(TagMessage::ToggleArchived))
            .padding([3, 10])
            .style(theme::style::secondary_button);
        let bar = row![
            container(items.wrap().vertical_spacing(4)).width(Fill),
            tooltip(archive, hint(tip), tooltip::Position::Bottom),
        ]
        .spacing(8)
        .align_y(Center);
        Some(container(bar).padding([2, 12]).width(Fill).into())
    }

    pub(in crate::browser) fn tag_cloud(&self) -> Option<Element<'_, Message>> {
        let list = self.tagging.list();
        if list.tags.is_empty() {
            return None;
        }
        let mut tags = Row::new().spacing(6);
        for tag in &list.tags {
            let label = format!("{} {}", tag.name, tag.documents);
            tags = tags.push(
                button(text(label).size(SIZE))
                    .on_press(tagging(TagMessage::Filter(tag.name.clone())))
                    .padding([3, 8])
                    .style(theme::style::secondary_button),
            );
        }
        Some(
            column![
                text("標籤（不含已歸檔的文件）").size(14).style(faded_text),
                tags.wrap().vertical_spacing(6),
            ]
            .spacing(6)
            .into(),
        )
    }
}

fn chip<'a>(tag: String, filter: Option<Message>, remove: Option<Message>) -> Element<'a, Message> {
    let name = button(text(tag).size(SIZE))
        .on_press_maybe(filter)
        .padding([2, 6])
        .style(theme::style::text_button);
    let close = button(text("×").size(SIZE))
        .on_press_maybe(remove)
        .padding([2, 4])
        .style(theme::style::text_button);
    let close = tooltip(close, hint("移除這個標籤"), tooltip::Position::Bottom);
    let body = row![
        tooltip(name, hint(FILTER_HINT), tooltip::Position::Bottom),
        close
    ]
    .align_y(Center);
    container(body)
        .padding([0, 4])
        .style(theme::style::tooltip)
        .into()
}

pub(in crate::browser) fn badge(label: &str) -> Element<'_, Message> {
    container(text(label).size(12))
        .padding([2, 8])
        .style(container::primary)
        .into()
}
