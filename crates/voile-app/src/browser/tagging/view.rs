use iced::widget::{Id, Row, column, container, row, text, tooltip};
use iced::{Center, Element, Fill};

use super::TagMessage;
use super::anchored::{Handlers, anchored};
use super::panel::panel;
use crate::browser::tab::Tab;
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::theme::{self, Icon, IconShape, Kind, Shape, glyph};

const LONGEST_NAME: f32 = 240.0;
const ADD_HINT: &str = "新增標籤";
const FILTER_HINT: &str = "用這個標籤搜尋書庫";
const ARCHIVE_HINT: &str =
    "在 frontmatter 加上 archived: true；歸檔的文件預設不出現在搜尋與標籤列表";
const UNARCHIVE_HINT: &str = "拿掉 frontmatter 的 archived，讓文件回到搜尋與標籤列表";

fn tagging(message: TagMessage) -> Message {
    Message::Tagging(message)
}

impl Browser {
    pub(in crate::browser) fn tag_bar(&self, tab: &Tab) -> Option<Element<'_, Message>> {
        let target = self.tag_target(tab)?;
        let picking = self.tag_offer().filter(|(picker, _)| picker.tab == tab.id);
        let enabled = target.enabled;
        let when = |message: TagMessage| enabled.then_some(tagging(message));
        let mut items = Row::new()
            .spacing(6)
            .align_y(Center)
            .push(glyph(Icon::Tag).tint(|theme| theme::scheme(theme).muted));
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
        let kind = if picking.is_some() {
            Kind::Selected
        } else {
            Kind::Icon
        };
        let add = theme::icon_button(Icon::Plus, IconShape::Small, kind)
            .on_press_maybe(when(TagMessage::Open));
        let add = tooltip(add, hint(ADD_HINT), tooltip::Position::Bottom);
        items = items.push(container(add).id(add_id()));
        let (label, tip) = if target.metadata.archived {
            ("取消歸檔", UNARCHIVE_HINT)
        } else {
            ("歸檔", ARCHIVE_HINT)
        };
        let archive = theme::button_with(Icon::Archive, label, Shape::Small, Kind::Secondary)
            .on_press_maybe(when(TagMessage::ToggleArchived));
        let bar = row![
            container(items.wrap().vertical_spacing(4)).width(Fill),
            tooltip(archive, hint(tip), tooltip::Position::Bottom),
        ]
        .spacing(8);
        let bar = container(bar).padding([2, 12]).width(Fill);
        let panel = picking.map(|(picker, offer)| panel(picker, offer));
        let handlers = Handlers {
            step: |forward| tagging(TagMessage::Step { forward }),
            submit: tagging(TagMessage::Submit),
            compose: |composing| tagging(TagMessage::Composing(composing)),
            press: tagging(TagMessage::KeepTyping),
            dismiss: tagging(TagMessage::Close),
        };
        Some(anchored(bar, panel, add_id(), handlers).into())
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
                theme::button(label, Shape::Chip, Kind::Secondary)
                    .on_press(tagging(TagMessage::Filter(tag.name.clone()))),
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

fn add_id() -> Id {
    Id::new("tag-add")
}

fn chip<'a>(tag: String, filter: Option<Message>, remove: Option<Message>) -> Element<'a, Message> {
    let enabled = filter.is_some();
    let name = theme::chip_name(tag).on_press_maybe(filter);
    let close = theme::icon_button(Icon::Close, IconShape::Mini, Kind::Icon).on_press_maybe(remove);
    let close = tooltip(close, hint("移除這個標籤"), tooltip::Position::Bottom);
    let body = row![
        container(tooltip(name, hint(FILTER_HINT), tooltip::Position::Bottom))
            .max_width(LONGEST_NAME),
        close
    ]
    .align_y(Center);
    theme::chip_frame(body, enabled)
}

pub(in crate::browser) fn badge(label: &str) -> Element<'_, Message> {
    container(text(label).size(12))
        .padding([2, 8])
        .style(theme::style::badge)
        .into()
}
