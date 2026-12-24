use std::io::Cursor;
use std::sync::LazyLock;

use iced::widget::image::{FilterMethod, Handle};
use iced::widget::{Space, column, container, image, rich_text, row, span, text};
use iced::{Color, Element, Theme, border};

use super::SettingsMessage;
use crate::browser::view::faded_text;
use crate::browser::{APP_NAME, JAPANESE_NAME, Message};
use crate::render;
use crate::theme;

const ICON: &[u8] = include_bytes!("../../../assets/icon-32.png");
const ICON_SIZE: f32 = 96.0;
pub(in crate::browser) const TAGLINE: &str = "像逛書庫一樣，瀏覽 Markdown。";
pub(in crate::browser) const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
pub(in crate::browser) const REPOSITORY_ID: &str = "about-repository";
const DESCRIPTION: &str =
    "在本機 Markdown 文件之間透過分頁和連結瀏覽，\n並直接在排版後的畫面上編輯。";
const STATE: &str = "開發中";
const FONTS: &str = "字型：Noto Sans TC、Noto Serif TC（SIL OFL 1.1）、DejaVu Sans Mono";

static ICON_HANDLE: LazyLock<Option<Handle>> = LazyLock::new(|| decode(ICON));

fn decode(png: &[u8]) -> Option<Handle> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    if frame.color_type != png::ColorType::Rgba || frame.bit_depth != png::BitDepth::Eight {
        return None;
    }
    rgba.truncate(frame.buffer_size());
    Some(Handle::from_rgba(frame.width, frame.height, rgba))
}

pub(super) fn about(link: Color) -> Element<'static, Message> {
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
    let repository = rich_text![
        span("原始碼："),
        span(REPOSITORY).color(link).underline(true).link(()),
    ]
    .size(12)
    .style(faded_text)
    .on_link_click(|()| Message::Settings(SettingsMessage::OpenRepository));
    let details = column![
        text(APP_NAME).size(40).font(render::heading_font()),
        text(JAPANESE_NAME).size(13).style(faded_text),
        text(TAGLINE).size(19).font(render::heading_font()),
        text(DESCRIPTION).size(14).line_height(1.7),
        badge,
        text(format!("版本 {}", env!("CARGO_PKG_VERSION")))
            .size(12)
            .style(faded_text),
        container(repository).id(REPOSITORY_ID),
        text(FONTS).size(12).style(faded_text),
    ]
    .spacing(10);
    container(row![icon, details].spacing(36))
        .padding([16, 8])
        .into()
}

fn badge_style(theme: &Theme) -> container::Style {
    let scheme = theme::scheme(theme);
    container::Style::default()
        .background(scheme.selection)
        .color(scheme.selection_text)
        .border(border::rounded(6))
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
