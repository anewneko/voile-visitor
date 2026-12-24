use std::io::Cursor;
use std::sync::{Arc, OnceLock};

use iced::Size;
use iced::advanced::image::Handle;
use image::imageops::FilterType;
use image::{ImageReader, Limits};
use resvg::{tiny_skia, usvg};

use crate::i18n::images::Failure;
use crate::render::Picture;

pub(crate) const MAX_SIDE: u32 = 16_384;
pub(crate) const MAX_PIXELS: u64 = 40_000_000;
pub(crate) const MAX_TEXTURE: u32 = 2_048;
const MAX_ALLOCATION: u64 = 512 * 1024 * 1024;
const SVG_SCALE: f32 = 2.0;

pub(crate) fn decode(bytes: &[u8]) -> Picture {
    let result = if looks_like_svg(bytes) {
        svg(bytes)
    } else {
        raster(bytes)
    };
    result.unwrap_or_else(Picture::Failed)
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return true;
    }
    let head = &bytes[..bytes.len().min(1024)];
    let text = String::from_utf8_lossy(head);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with('<') && text.contains("<svg")
}

fn unreadable(error: &impl ToString) -> Failure {
    Failure::Unreadable {
        error: error.to_string(),
    }
}

fn raster(bytes: &[u8]) -> Result<Picture, Failure> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| unreadable(&error))?;
    if reader.format().is_none() {
        return Err(Failure::UnsupportedFormat);
    }
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| unreadable(&error))?;
    check_dimensions(width, height)?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| unreadable(&error))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOCATION);
    reader.limits(limits);
    let image = reader.decode().map_err(|error| match error {
        image::ImageError::Unsupported(_) => Failure::UnsupportedFormat,
        image::ImageError::Limits(_) => Failure::TooLarge { width, height },
        other => Failure::Damaged {
            error: other.to_string(),
        },
    })?;
    let image = if width > MAX_TEXTURE || height > MAX_TEXTURE {
        let (fit_width, fit_height) = shrink(width, height, MAX_TEXTURE);
        image.resize_exact(fit_width, fit_height, FilterType::Triangle)
    } else {
        image
    };
    let rgba = image.into_rgba8();
    Ok(Picture::Ready {
        handle: Handle::from_rgba(rgba.width(), rgba.height(), rgba.into_raw()),
        size: Size::new(side(width), side(height)),
    })
}

pub(crate) fn check_dimensions(width: u32, height: u32) -> Result<(), Failure> {
    if width == 0 || height == 0 {
        return Err(Failure::Empty);
    }
    if width > MAX_SIDE || height > MAX_SIDE || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(Failure::TooLarge { width, height });
    }
    Ok(())
}

pub(crate) fn shrink(width: u32, height: u32, limit: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= limit {
        return (width, height);
    }
    let scale = f64::from(limit) / f64::from(longest);
    let scaled = |side: u32| to_pixels((f64::from(side) * scale).round());
    (scaled(width), scaled(height))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "呼叫端已把值限制在 1 到圖集上限 2048 之間，先夾住範圍再轉型"
)]
fn to_pixels(value: f64) -> u32 {
    value.clamp(1.0, f64::from(MAX_SIDE)) as u32
}

fn side(pixels: u32) -> f32 {
    f32::from(u16::try_from(pixels).unwrap_or(u16::MAX))
}

fn fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut database = usvg::fontdb::Database::new();
            database.load_system_fonts();
            Arc::new(database)
        })
        .clone()
}

fn only_vector(kind: usvg::ImageKind) -> Option<usvg::ImageKind> {
    matches!(kind, usvg::ImageKind::SVG(_)).then_some(kind)
}

fn vector_images() -> usvg::ImageHrefResolver<'static> {
    let data = usvg::ImageHrefResolver::default_data_resolver();
    usvg::ImageHrefResolver {
        resolve_data: Box::new(move |mime, bytes, options| {
            data(mime, bytes, options).and_then(only_vector)
        }),
        resolve_string: Box::new(|_, _| None),
    }
}

fn svg(bytes: &[u8]) -> Result<Picture, Failure> {
    let options = usvg::Options {
        fontdb: fonts(),
        image_href_resolver: vector_images(),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(bytes, &options).map_err(|error| match error {
        usvg::Error::ElementsLimitReached => Failure::ComplexSvg,
        other => Failure::InvalidSvg {
            error: other.to_string(),
        },
    })?;
    let natural = tree.size();
    let (width, height) = (natural.width(), natural.height());
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return Err(Failure::SvgWithoutSize);
    }
    let longest = width.max(height);
    let scale = SVG_SCALE.min(side(MAX_TEXTURE) / longest);
    let pixels = |side: f32| to_pixels(f64::from(side * scale).ceil());
    let mut pixmap =
        tiny_skia::Pixmap::new(pixels(width), pixels(height)).ok_or(Failure::LargeSvg)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let rgba: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    Ok(Picture::Ready {
        handle: Handle::from_rgba(pixmap.width(), pixmap.height(), rgba),
        size: Size::new(width, height),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Handle, MAX_TEXTURE, check_dimensions, decode, shrink};
    use crate::render::Picture;

    const RED_BOX: &str = r#"<rect width="4" height="4" fill="red"/>"#;
    const BLUE_BOX: &str = r#"<rect width="4" height="4" fill="blue"/>"#;
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const CLEAR: [u8; 4] = [0; 4];

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([1, 2, 3, 255]));
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    fn size_of(picture: &Picture) -> (f32, f32) {
        match picture {
            Picture::Ready { size, .. } => (size.width, size.height),
            other => panic!("應能解碼：{other:?}"),
        }
    }

    #[test]
    fn decodes_png_with_its_natural_size() {
        assert_eq!(size_of(&decode(&png(30, 20))), (30.0, 20.0));
    }

    #[test]
    fn huge_textures_keep_natural_size_but_shrink_pixels() {
        assert_eq!(shrink(4096, 1024, MAX_TEXTURE), (2048, 512));
        assert_eq!(shrink(100, 50, MAX_TEXTURE), (100, 50));
        assert_eq!(size_of(&decode(&png(3000, 10))), (3000.0, 10.0));
    }

    #[test]
    fn rejects_unknown_formats_and_oversized_dimensions() {
        assert!(matches!(
            decode(b"not an image"),
            Picture::Failed(reason) if reason == "格式不支援"
        ));
        assert!(check_dimensions(20_000, 10).is_err());
        assert!(check_dimensions(8_000, 8_000).is_err());
        assert!(check_dimensions(0, 10).is_err());
        assert!(check_dimensions(4_000, 3_000).is_ok());
    }

    #[test]
    fn renders_svg_at_its_declared_size() {
        let svg = br#"<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" width="40" height="10"><rect width="40" height="10" fill="red"/></svg>"#;
        assert_eq!(size_of(&decode(svg)), (40.0, 10.0));
        assert!(matches!(decode(b"<svg"), Picture::Failed(_)));
    }

    fn svg_of(content: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">{content}</svg>"#)
    }

    fn colors(content: &str) -> HashSet<[u8; 4]> {
        match decode(svg_of(content).as_bytes()) {
            Picture::Ready {
                handle: Handle::Rgba { pixels, .. },
                ..
            } => pixels.as_chunks::<4>().0.iter().copied().collect(),
            other => panic!("應能解碼：{other:?}"),
        }
    }

    fn image(href: &str) -> String {
        format!(r#"<image width="4" height="4" href="{href}"/>"#)
    }

    fn inline_svg(content: &str) -> String {
        let escaped = svg_of(content)
            .replace('<', "%3c")
            .replace('>', "%3e")
            .replace('"', "%22");
        image(&format!("data:image/svg+xml,{escaped}"))
    }

    fn with_outside_svg(name: &str, check: impl FnOnce(&str)) {
        let path = std::env::temp_dir().join(format!("voile-{name}-{}.svg", std::process::id()));
        std::fs::write(&path, svg_of(BLUE_BOX)).unwrap();
        check(&path.display().to_string());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn raster_images_inside_svg_are_left_out_because_they_bypass_the_size_limits() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
        assert_eq!(colors(RED_BOX), HashSet::from([RED]));
        assert_eq!(
            colors(&image(&format!("data:image/png;base64,{png}"))),
            HashSet::from([CLEAR])
        );
    }

    #[test]
    fn svg_never_reads_the_files_it_points_to() {
        with_outside_svg("outside", |path| {
            let filter = format!(
                r#"<filter id="f" x="0" y="0" width="1" height="1"><feImage href="{path}"/></filter><rect width="4" height="4" filter="url(#f)"/>"#
            );
            for outside in [filter, image(path), image(&path.replace('\\', "/"))] {
                let drawn = colors(&outside);
                assert!(!drawn.contains(&BLUE), "讀了外部檔案：{outside}");
            }
            let below = colors(&format!("{RED_BOX}{}", image(path)));
            assert_eq!(below, HashSet::from([RED]), "其餘部分照常顯示");
        });
    }

    #[test]
    fn inline_svg_is_drawn_but_cannot_read_files_either() {
        assert_eq!(colors(&inline_svg(BLUE_BOX)), HashSet::from([BLUE]));
        with_outside_svg("nested", |path| {
            let nested = inline_svg(&format!("{RED_BOX}{}", image(path)));
            assert_eq!(colors(&nested), HashSet::from([RED]));
        });
    }
}
