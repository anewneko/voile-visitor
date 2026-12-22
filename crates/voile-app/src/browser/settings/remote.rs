use iced::widget::{Column, button, column, container, row, text, text_input};
use iced::{Center, Element, Fill, Theme};
use voile_core::preferences::RemoteImages;

use super::view::{TEXT_SIZE, setting};
use super::{CacheSize, Settings, SettingsMessage};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::images::{CACHE_DAYS, CACHE_LIMIT};
use crate::theme;

const PRIVACY: &str = "載入網路圖片時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。";
const SESSION_NOTE: &str = "點了才載入時：在文件裡點一下圖片只載入那一張，按標籤列下方的「載入網路圖片」載入這份文件全部的網路圖片；這兩種允許只記到關閉程式為止。";
const HOST_INPUT: &str = "settings-host";

fn settings(message: SettingsMessage) -> Message {
    Message::Settings(message)
}

impl Browser {
    pub(super) fn image_settings<'a>(&'a self, state: &'a Settings) -> Element<'a, Message> {
        let policy = self.preferences.remote_images;
        let choice = |label: &'static str, value: RemoteImages| {
            let chosen = policy == value;
            button(text(label).size(TEXT_SIZE))
                .on_press(settings(SettingsMessage::RemoteImages(value)))
                .padding([5, 14])
                .style(if chosen {
                    theme::style::selected_button
                } else {
                    theme::style::secondary_button
                })
        };
        column![
            setting(
                "預設載入方式",
                PRIVACY,
                column![
                    row![
                        choice("點了才載入", RemoteImages::Ask),
                        choice("一律載入", RemoteImages::Always),
                    ]
                    .spacing(8),
                    text(SESSION_NOTE).size(13).style(faded_text),
                ]
                .spacing(8),
            ),
            setting(
                "信任的網域",
                "這些網域（含子網域）的圖片不必點就會載入。",
                self.trusted_hosts(state),
            ),
            setting(
                "圖片快取",
                format!(
                    "下載過的圖片保留 {CACHE_DAYS} 天、上限 {}；快取裡有的圖片不必允許也會直接顯示（不連網）。",
                    size_label(CACHE_LIMIT)
                ),
                cache_row(state.cache),
            ),
        ]
        .spacing(24)
        .into()
    }

    fn trusted_hosts<'a>(&'a self, state: &'a Settings) -> Element<'a, Message> {
        let hosts = &self.preferences.trusted_hosts;
        let list: Element<'a, Message> = if hosts.is_empty() {
            text("還沒有信任的網域。").size(13).style(faded_text).into()
        } else {
            Column::with_children(hosts.iter().map(|host| {
                row![
                    text(host.as_str()).size(TEXT_SIZE).width(Fill),
                    button(text("移除").size(13))
                        .on_press(settings(SettingsMessage::RemoveHost(host.clone())))
                        .padding([2, 10])
                        .style(theme::style::text_button),
                ]
                .align_y(Center)
                .into()
            }))
            .spacing(4)
            .max_width(480)
            .into()
        };
        let input = text_input("輸入網域或網址，例如 example.com", &state.host)
            .id(HOST_INPUT)
            .on_input(|host| settings(SettingsMessage::HostChanged(host)))
            .on_submit(settings(SettingsMessage::AddHost))
            .size(TEXT_SIZE)
            .padding(6)
            .width(320)
            .style(theme::style::input);
        let add = button(text("加入").size(TEXT_SIZE))
            .on_press_maybe(
                (!state.host.trim().is_empty()).then_some(settings(SettingsMessage::AddHost)),
            )
            .padding([5, 14])
            .style(theme::style::secondary_button);
        let mut body = column![
            list,
            row![theme::focus_ring(input), add]
                .spacing(8)
                .align_y(Center)
        ]
        .spacing(10);
        if let Some(error) = &state.host_error {
            body = body.push(text(error.as_str()).size(13).style(danger_text));
        }
        body.into()
    }
}

fn cache_row<'a>(cache: CacheSize) -> Element<'a, Message> {
    let (label, clearable) = match cache {
        CacheSize::Unavailable => ("找不到設定資料夾，沒有圖片快取。".to_owned(), false),
        CacheSize::Measuring => ("目前大小：計算中…".to_owned(), false),
        CacheSize::Known(size) => (format!("目前大小：{}", size_label(size)), size > 0),
        CacheSize::Clearing => ("清除中…".to_owned(), false),
    };
    let clear = button(text("清除快取").size(TEXT_SIZE))
        .on_press_maybe(clearable.then_some(settings(SettingsMessage::ClearCache)))
        .padding([5, 14])
        .style(theme::style::secondary_button);
    container(
        row![text(label).size(TEXT_SIZE), clear]
            .spacing(16)
            .align_y(Center),
    )
    .into()
}

pub(super) fn size_label(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    match bytes {
        0 => "0 MB".to_owned(),
        b if b < MB => format!("{} KB", b.div_ceil(KB)),
        b => {
            let tenths = (b * 10 + MB / 2) / MB;
            if tenths.is_multiple_of(10) {
                format!("{} MB", tenths / 10)
            } else {
                format!("{}.{} MB", tenths / 10, tenths % 10)
            }
        }
    }
}

fn danger_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme::scheme(theme).danger),
    }
}
