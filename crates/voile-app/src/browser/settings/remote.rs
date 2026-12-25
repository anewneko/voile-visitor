use iced::widget::{Column, column, container, row, text, text_input};
use iced::{Center, Element, Fill, Theme};
use voile_core::preferences::RemoteImages;

use super::view::{TEXT_SIZE, setting};
use super::{CacheSize, Settings, SettingsMessage};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::i18n::settings as words;
use crate::images::{CACHE_DAYS, CACHE_LIMIT};
use crate::theme::{self, Icon, Kind, Shape};

const HOST_INPUT: &str = "settings-host";

fn settings(message: SettingsMessage) -> Message {
    Message::Settings(message)
}

impl Browser {
    pub(super) fn image_settings<'a>(&'a self, state: &'a Settings) -> Element<'a, Message> {
        let policy = self.preferences.remote_images;
        let choice = |label: words::Images, value: RemoteImages| {
            theme::button(label, Shape::Medium, Kind::chosen(policy == value))
                .on_press(settings(SettingsMessage::RemoteImages(value)))
        };
        column![
            setting(
                words::Images::Policy,
                words::Images::PolicyNote,
                column![
                    row![
                        choice(words::Images::Ask, RemoteImages::Ask),
                        choice(words::Images::Always, RemoteImages::Always),
                    ]
                    .spacing(8),
                    text(words::Images::AskNote).size(13).style(faded_text),
                ]
                .spacing(8),
            ),
            setting(
                words::Images::Hosts,
                words::Images::HostsNote,
                self.trusted_hosts(state),
            ),
            setting(
                words::Images::Cache,
                words::Images::CacheNote {
                    days: CACHE_DAYS,
                    limit: size_label(CACHE_LIMIT),
                },
                cache_row(state.cache),
            ),
        ]
        .spacing(24)
        .into()
    }

    fn trusted_hosts<'a>(&'a self, state: &'a Settings) -> Element<'a, Message> {
        let hosts = &self.preferences.trusted_hosts;
        let list: Element<'a, Message> = if hosts.is_empty() {
            text(words::Images::NoHosts)
                .size(13)
                .style(faded_text)
                .into()
        } else {
            Column::with_children(hosts.iter().map(|host| {
                row![
                    theme::user_text(host.as_str()).size(TEXT_SIZE).width(Fill),
                    theme::button(words::Images::RemoveHost, Shape::Small, Kind::Text)
                        .on_press(settings(SettingsMessage::RemoveHost(host.clone()))),
                ]
                .align_y(Center)
                .into()
            }))
            .spacing(4)
            .max_width(480)
            .into()
        };
        let input = text_input(&words::Images::HostInput.to_string(), &state.host)
            .id(HOST_INPUT)
            .on_input(|host| settings(SettingsMessage::HostChanged(host)))
            .on_submit(settings(SettingsMessage::AddHost))
            .size(TEXT_SIZE)
            .padding(6)
            .width(320)
            .style(theme::style::input);
        let add = theme::button_with(
            Icon::Plus,
            words::Images::AddHost,
            Shape::Medium,
            Kind::Secondary,
        )
        .on_press_maybe(
            (!state.host.trim().is_empty()).then_some(settings(SettingsMessage::AddHost)),
        );
        let mut body = column![
            list,
            row![theme::focus_ring(input), add]
                .spacing(8)
                .align_y(Center)
                .wrap()
        ]
        .spacing(10);
        if let Some(error) = &state.host_error {
            body = body.push(text(error).size(13).style(danger_text));
        }
        body.into()
    }
}

fn cache_row<'a>(cache: CacheSize) -> Element<'a, Message> {
    let (label, clearable) = match cache {
        CacheSize::Unavailable => (words::Images::CacheUnavailable, false),
        CacheSize::Measuring => (words::Images::CacheMeasuring, false),
        CacheSize::Known(size) => (
            words::Images::CacheSize {
                size: size_label(size),
            },
            size > 0,
        ),
        CacheSize::Clearing => (words::Images::CacheClearing, false),
    };
    let clear = theme::button(words::Images::ClearCache, Shape::Medium, Kind::Secondary)
        .on_press_maybe(clearable.then_some(settings(SettingsMessage::ClearCache)));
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
