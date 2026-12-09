use std::io::Cursor;

use iced::window::{self, Icon};

const WINDOW_ICON: &[u8] = include_bytes!("../../assets/icon-32.png");

pub(crate) fn window_icon() -> Option<Icon> {
    decode(WINDOW_ICON)
}

fn decode(png: &[u8]) -> Option<Icon> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    if frame.color_type != png::ColorType::Rgba || frame.bit_depth != png::BitDepth::Eight {
        return None;
    }
    rgba.truncate(frame.buffer_size());
    window::icon::from_rgba(rgba, frame.width, frame.height).ok()
}

#[cfg(test)]
mod tests {
    use super::{decode, window_icon};

    #[test]
    fn the_bundled_window_icon_decodes() {
        assert!(window_icon().is_some());
    }

    #[test]
    fn broken_images_give_no_icon_instead_of_panicking() {
        assert!(decode(b"not a png").is_none());
        assert!(decode(&super::WINDOW_ICON[..40]).is_none());
    }
}
