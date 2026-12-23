use iced::widget::{button, column, container, row, text, tooltip};
use iced::{Center, Element, Fill};

use super::super::settings::SettingsMessage;
use super::super::tab::Tab;
use super::super::view::{BAR_TEXT_SIZE, faded_text, hint};
use super::super::{Browser, Message};
use super::ImageMessage;
use crate::theme;

const LOAD_HINT: &str =
    "只載入這份文件的網路圖片；在關閉 app 之前，這份文件重新整理或再次開啟時也會自動載入";

impl Browser {
    #[cfg(test)]
    pub(in crate::browser) fn image_bar(&self) -> Option<Element<'_, Message>> {
        self.image_bar_of(self.active_tab()?)
    }

    pub(in crate::browser) fn image_bar_of(&self, tab: &Tab) -> Option<Element<'_, Message>> {
        let count = tab.content.loaded()?.page.blocked_count();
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
        let mut actions = row![].spacing(8).align_y(Center);
        let hosts = self.blocked_hosts(tab.id);
        if let (1, Some(host)) = (hosts.len(), hosts.first()) {
            let trust = button(text("一律信任這個網域").size(BAR_TEXT_SIZE))
                .on_press(Message::Settings(SettingsMessage::TrustHost(host.clone())))
                .padding([3, 10])
                .style(theme::style::text_button);
            let tip = format!("之後 {host} 的網路圖片不必點就會載入；可在設定的「網路圖片」移除");
            actions = actions.push(tooltip(trust, hint(tip), tooltip::Position::Bottom));
        }
        let actions = actions.push(tooltip(load, hint(LOAD_HINT), tooltip::Position::Bottom));
        let note = container(note).width(Fill);
        let bar: Element<'_, Message> = if self.split.is_some() {
            column![note, actions.wrap().vertical_spacing(4)]
                .spacing(4)
                .into()
        } else {
            row![note, actions].spacing(8).align_y(Center).into()
        };
        Some(container(bar).padding([4, 24]).width(Fill).into())
    }
}
