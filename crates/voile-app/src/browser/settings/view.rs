use iced::widget::{Column, button, column, container, row, scrollable, text, tooltip};
use iced::{Center, Element, Fill};

use super::{Section, Settings, SettingsMessage, about, keys};
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::view::{faded_text, hint};
use crate::browser::zoom::ZoomMessage;
use crate::browser::{Browser, Message};
use crate::render::Zoom;
use crate::theme;

const NAV_WIDTH: f32 = 168.0;
pub(super) const HEADING_SIZE: f32 = 17.0;
pub(super) const TEXT_SIZE: f32 = 14.0;

impl Browser {
    pub(in crate::browser) fn settings_view<'a>(
        &'a self,
        settings: &'a Settings,
    ) -> Element<'a, Message> {
        let nav = Column::with_children(Section::ALL.map(|section| {
            let style = if section == settings.section {
                theme::style::selected_row
            } else {
                theme::style::text_button
            };
            button(text(section.title()).size(TEXT_SIZE))
                .on_press(Message::Settings(SettingsMessage::Show(section)))
                .width(Fill)
                .padding([6, 12])
                .style(style)
                .into()
        }))
        .spacing(2)
        .width(NAV_WIDTH);
        let content = match settings.section {
            Section::Appearance => self.appearance(),
            Section::Images => self.image_settings(settings),
            Section::Keys => keys::keys(),
            Section::About => about::about(),
        };
        let content = column![
            text(settings.section.title())
                .size(HEADING_SIZE)
                .font(crate::render::ui_bold_font()),
            content,
        ]
        .spacing(16);
        let divider = container(column![])
            .width(1)
            .height(Fill)
            .style(theme::style::divider);
        let body = row![
            container(nav).padding([16, 12]),
            divider,
            scrollable(container(content).padding([20, 28]).width(Fill))
                .width(Fill)
                .height(Fill),
        ]
        .height(Fill);
        frame("設定", body, DialogSize::Large)
    }

    fn appearance(&self) -> Element<'_, Message> {
        let choice = |label: &'static str, dark: bool| {
            let chosen = self.dark == dark;
            button(text(label).size(TEXT_SIZE))
                .on_press(Message::Settings(SettingsMessage::Dark(dark)))
                .padding([5, 14])
                .style(if chosen {
                    theme::style::selected_button
                } else {
                    theme::style::secondary_button
                })
        };
        let zoom = self.zoom_level();
        let step = |label: &'static str, message: ZoomMessage, enabled: bool| {
            button(text(label).size(TEXT_SIZE))
                .on_press_maybe(enabled.then_some(Message::Zoom(message)))
                .padding([5, 12])
                .style(theme::style::secondary_button)
        };
        let smaller = step("－", ZoomMessage::Smaller, zoom.smaller() != zoom);
        let larger = step("＋", ZoomMessage::Larger, zoom.larger() != zoom);
        let zoom_row = row![
            tooltip(smaller, hint("縮小（Ctrl+－）"), tooltip::Position::Bottom),
            container(text(zoom.label()).size(TEXT_SIZE))
                .width(64)
                .center_x(64),
            tooltip(larger, hint("放大（Ctrl+＝）"), tooltip::Position::Bottom),
            step("回到 100%", ZoomMessage::Reset, !zoom.is_default()),
        ]
        .spacing(8)
        .align_y(Center);
        column![
            setting(
                "主題",
                "介面與閱讀區的配色。",
                row![choice("淺色", false), choice("深色", true)].spacing(8),
            ),
            setting(
                "字級",
                format!(
                    "閱讀區的字級倍率（{}%～{}%），和 Ctrl＋＝／－ 是同一個值；介面不跟著縮放。",
                    Zoom::MIN,
                    Zoom::MAX
                ),
                zoom_row,
            ),
        ]
        .spacing(24)
        .into()
    }
}

pub(super) fn setting<'a>(
    title: &'a str,
    note: impl text::IntoFragment<'a>,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        text(title)
            .size(TEXT_SIZE)
            .font(crate::render::ui_bold_font()),
        text(note).size(13).style(faded_text),
        control.into(),
    ]
    .spacing(8)
    .into()
}
