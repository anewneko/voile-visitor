use iced::widget::{button, container, row, text, tooltip};
use iced::{Center, Element, Fill};

use super::super::view::{BAR_TEXT_SIZE, faded_text, hint};
use super::super::{Browser, Message};
use super::ImageMessage;
use crate::theme;

const LOAD_HINT: &str =
    "只載入這份文件的網路圖片；在關閉 app 之前，這份文件重新整理或再次開啟時也會自動載入";

impl Browser {
    pub(in crate::browser) fn image_bar(&self) -> Option<Element<'_, Message>> {
        let count = self.active_tab()?.content.loaded()?.page.blocked_count();
        if count == 0 {
            return None;
        }
        let note = text(format!(
            "這份文件有 {count} 張網路圖片沒有載入。載入時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。"
        ))
        .size(BAR_TEXT_SIZE)
        .style(faded_text);
        let load = button(text("載入網路圖片").size(BAR_TEXT_SIZE))
            .on_press(Message::Images(ImageMessage::LoadAll))
            .padding([3, 10])
            .style(theme::style::secondary_button);
        let bar = row![
            container(note).width(Fill),
            tooltip(load, hint(LOAD_HINT), tooltip::Position::Bottom),
        ]
        .spacing(8)
        .align_y(Center);
        Some(container(bar).padding([4, 24]).width(Fill).into())
    }
}
