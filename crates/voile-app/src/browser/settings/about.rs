use std::io::Cursor;
use std::sync::LazyLock;

use iced::widget::image::{FilterMethod, Handle};
use iced::widget::{Space, column, container, image, rich_text, row, span, text};
use iced::{Color, Element};

use super::SettingsMessage;
use crate::browser::view::faded_text;
use crate::browser::{APP_NAME, JAPANESE_NAME, Message};
use crate::i18n::settings as words;
use crate::render;

const ICON: &[u8] = include_bytes!("../../../assets/icon-32.png");
const ICON_SIZE: f32 = 96.0;
pub(in crate::browser) const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
pub(in crate::browser) const REPOSITORY_ID: &str = "about-repository";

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
    let repository = rich_text![
        span(words::About::Repository.to_string()),
        span(REPOSITORY).color(link).underline(true).link(()),
    ]
    .size(12)
    .style(faded_text)
    .on_link_click(|()| Message::Settings(SettingsMessage::OpenRepository));
    let details = column![
        text(APP_NAME).size(40).font(render::heading_font()),
        text(JAPANESE_NAME).size(13).style(faded_text),
        text(words::About::Tagline)
            .size(19)
            .font(render::heading_font()),
        text(words::About::Description).size(14).line_height(1.7),
        text(words::About::Version {
            version: env!("CARGO_PKG_VERSION"),
        })
        .size(12)
        .style(faded_text),
        container(repository).id(REPOSITORY_ID),
        text(words::About::Fonts).size(12).style(faded_text),
    ]
    .spacing(10);
    container(row![icon, details].spacing(36))
        .padding([16, 8])
        .into()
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
