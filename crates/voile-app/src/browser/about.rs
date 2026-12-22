use std::io::Cursor;
use std::sync::LazyLock;

use iced::widget::image::{FilterMethod, Handle};
use iced::widget::{
    Space, button, center, column, container, image, mouse_area, opaque, row, text,
};
use iced::{Center, Color, Element, Fill, Theme, border};

use super::view::faded_text;
use super::{APP_NAME, Browser, JAPANESE_NAME, Message};
use crate::render;
use crate::theme;

const ICON: &[u8] = include_bytes!("../../assets/icon-32.png");
const ICON_SIZE: f32 = 96.0;
pub(super) const TAGLINE: &str = "像逛書庫一樣，瀏覽 Markdown。";
const DESCRIPTION: &str =
    "在本機 Markdown 文件之間透過分頁和連結瀏覽，\n並直接在排版後的畫面上編輯。";
const STATE: &str = "開發中";
const FONTS: &str = "字型：Noto Sans TC、Noto Serif TC（SIL OFL 1.1）、DejaVu Sans Mono";

static ICON_HANDLE: LazyLock<Option<Handle>> = LazyLock::new(|| decode(ICON));

pub(crate) fn decode(png: &[u8]) -> Option<Handle> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    if frame.color_type != png::ColorType::Rgba || frame.bit_depth != png::BitDepth::Eight {
        return None;
    }
    rgba.truncate(frame.buffer_size());
    Some(Handle::from_rgba(frame.width, frame.height, rgba))
}

impl Browser {
    pub(super) fn about_view() -> Element<'static, Message> {
        let close = button(text("×").size(18))
            .on_press(Message::About(false))
            .padding([0, 8])
            .style(theme::style::text_button);
        let header =
            row![text(format!("關於 {APP_NAME}")).size(15).width(Fill), close].align_y(Center);
        let icon: Element<'static, Message> = match ICON_HANDLE.as_ref() {
            Some(handle) => image(handle.clone())
                .width(ICON_SIZE)
                .height(ICON_SIZE)
                .filter_method(FilterMethod::Nearest)
                .into(),
            None => Space::new().width(ICON_SIZE).height(ICON_SIZE).into(),
        };
        let badge = container(text(STATE).size(14).font(render::ui_bold_font()))
            .padding([6, 14])
            .style(badge_style);
        let details = column![
            text(APP_NAME).size(40).font(render::heading_font()),
            text(JAPANESE_NAME).size(13).style(faded_text),
            text(TAGLINE).size(19).font(render::heading_font()),
            text(DESCRIPTION).size(14).line_height(1.7),
            badge,
            text(format!("版本 {}", env!("CARGO_PKG_VERSION")))
                .size(12)
                .style(faded_text),
            text(FONTS).size(12).style(faded_text),
        ]
        .spacing(10);
        let body = row![icon, details].spacing(36);
        let divider = container(column![])
            .width(Fill)
            .height(1)
            .style(theme::style::divider);
        let card = container(
            column![
                container(header).padding([12, 24]),
                divider,
                container(body).padding([32, 48])
            ]
            .width(Fill),
        )
        .max_width(720)
        .style(card_style);
        let backdrop = mouse_area(center(opaque(card)).padding(24).style(backdrop))
            .on_press(Message::About(false));
        opaque(backdrop)
    }
}

fn card_style(theme: &Theme) -> container::Style {
    let scheme = theme::scheme(theme);
    container::Style::default()
        .background(scheme.reading)
        .color(scheme.text)
        .border(border::rounded(12).color(scheme.border).width(1))
}

fn badge_style(theme: &Theme) -> container::Style {
    let scheme = theme::scheme(theme);
    container::Style::default()
        .background(scheme.selection)
        .color(scheme.selection_text)
        .border(border::rounded(6))
}

fn backdrop(_theme: &Theme) -> container::Style {
    container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.45))
}

#[cfg(test)]
mod tests {
    use super::{ICON, decode};

    #[test]
    fn the_about_icon_decodes() {
        assert!(decode(ICON).is_some());
        assert!(decode(b"not a png").is_none());
    }
}
