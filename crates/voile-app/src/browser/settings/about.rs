use std::io::Cursor;
use std::sync::LazyLock;

use iced::widget::image::{FilterMethod, Handle};
use iced::widget::{Space, column, container, image, responsive, rich_text, row, span, text};
use iced::{Color, Element, Shrink};

use super::SettingsMessage;
use crate::browser::view::faded_text;
use crate::browser::{APP_NAME, JAPANESE_NAME, Message};
use crate::i18n::settings as words;
use crate::render;

const ICON: &[u8] = include_bytes!("../../../assets/icon-32.png");
const ICON_SIZE: f32 = 96.0;
const BESIDE_WIDTH: f32 = 400.0;
const TWO_LINE_WIDTH: f32 = 540.0;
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

fn joined(paragraph: &str) -> String {
    let mut joined = String::new();
    for line in paragraph.lines() {
        if joined.ends_with(|c: char| c.is_ascii()) {
            joined.push(' ');
        }
        joined.push_str(line);
    }
    joined
}

pub(super) fn about(link: Color) -> Element<'static, Message> {
    responsive(move |size| details(link, size.width))
        .height(Shrink)
        .into()
}

fn details(link: Color, available: f32) -> Element<'static, Message> {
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
    let description = words::About::Description.to_string();
    let description = if available < TWO_LINE_WIDTH {
        joined(&description)
    } else {
        description
    };
    let details = column![
        text(APP_NAME).size(40).font(render::heading_font()),
        text(JAPANESE_NAME).size(13).style(faded_text),
        text(words::About::Tagline)
            .size(19)
            .font(render::heading_font()),
        text(description).size(14).line_height(1.7),
        text(words::About::Version {
            version: env!("CARGO_PKG_VERSION"),
        })
        .size(12)
        .style(faded_text),
        container(repository).id(REPOSITORY_ID),
        text(words::About::Fonts).size(12).style(faded_text),
    ]
    .spacing(10);
    let content: Element<'static, Message> = if available < BESIDE_WIDTH {
        column![icon, details].spacing(20).into()
    } else {
        row![icon, details].spacing(36).into()
    };
    container(content).padding([16, 8]).into()
}

#[cfg(test)]
mod tests {
    use super::{ICON, decode, joined};

    #[test]
    fn joining_lines_adds_a_space_only_after_latin_text() {
        assert_eq!(joined("links,\nand edit"), "links, and edit");
        assert_eq!(joined("瀏覽，\n並直接"), "瀏覽，並直接");
    }

    #[test]
    fn the_about_icon_decodes() {
        assert!(decode(ICON).is_some());
        assert!(decode(b"not a png").is_none());
    }
}
