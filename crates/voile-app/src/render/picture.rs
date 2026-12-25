use std::collections::{BTreeSet, HashMap};

use iced::Size;
use iced::advanced::image::Handle;

use super::page::Page;
use crate::i18n::Phrase;
use crate::i18n::images as words;

pub(crate) const PLACEHOLDER: &str = concat!(
    "\u{200B}",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "\u{200B}"
);
pub(crate) const PLACEHOLDER_GLYPHS: u16 = 64;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ImageSpec {
    pub src: String,
    pub alt: String,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Picture {
    Loading,
    Ready { handle: Handle, size: Size },
    Failed(words::Failure),
    Blocked,
}

pub(crate) type Pictures = HashMap<String, Picture>;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Media<'a> {
    pub specs: &'a [ImageSpec],
    pub pictures: &'a Pictures,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shown {
    Image(Handle, Size),
    Frame(Size),
    Label(String),
    Blocked(String),
}

impl Media<'_> {
    pub(crate) fn shown(&self, index: usize) -> Shown {
        let Some(spec) = self.specs.get(index) else {
            return Shown::Label(String::new());
        };
        match self.pictures.get(&spec.src) {
            Some(Picture::Ready { handle, size }) => {
                Shown::Image(handle.clone(), spec.sized(*size))
            }
            Some(Picture::Failed(reason)) => Shown::Label(spec.label(reason.clone())),
            Some(Picture::Blocked) => Shown::Blocked(spec.label(words::Waiting::Blocked)),
            Some(Picture::Loading) | None => match spec.declared() {
                Some(size) => Shown::Frame(size),
                None => Shown::Label(spec.label(words::Waiting::Loading)),
            },
        }
    }
}

impl ImageSpec {
    pub(crate) fn label(&self, reason: impl Into<Phrase>) -> String {
        let reason = reason.into();
        let alt = self.alt.trim();
        if alt.is_empty() {
            words::Caption::Nameless { reason }.to_string()
        } else {
            words::Caption::Named {
                alt: alt.to_owned(),
                reason,
            }
            .to_string()
        }
    }

    fn declared(&self) -> Option<Size> {
        match (self.width, self.height) {
            (Some(width), Some(height)) => Some(Size::new(width, height)),
            _ => None,
        }
    }

    pub(crate) fn sized(&self, natural: Size) -> Size {
        let ratio = if natural.width > 0.0 {
            natural.height / natural.width
        } else {
            1.0
        };
        match (self.width, self.height) {
            (Some(width), Some(height)) => Size::new(width, height),
            (Some(width), None) => Size::new(width, width * ratio),
            (None, Some(height)) if ratio > 0.0 => Size::new(height / ratio, height),
            _ => natural,
        }
    }
}

impl Page {
    pub(crate) fn image_sources(&self) -> BTreeSet<&str> {
        self.blocks
            .iter()
            .flat_map(|block| &block.parsed.images)
            .map(|spec| spec.src.as_str())
            .collect()
    }

    pub(crate) fn picture(&self, src: &str) -> Option<&Picture> {
        self.pictures.get(src)
    }

    pub(crate) fn blocked_count(&self) -> usize {
        self.image_sources()
            .into_iter()
            .filter(|src| self.pictures.get(*src) == Some(&Picture::Blocked))
            .count()
    }

    pub(crate) fn set_picture(&mut self, src: &str, picture: Picture) -> bool {
        if self.pictures.get(src) == Some(&picture) {
            return false;
        }
        self.pictures.insert(src.to_owned(), picture);
        true
    }

    pub(super) fn keep_until_loaded(&mut self, swaps: Vec<Swap>) {
        let kept: Vec<(String, Picture)> = swaps
            .into_iter()
            .filter_map(|swap| Some((swap.to, self.pictures.get(&swap.from)?.clone())))
            .collect();
        self.pictures.extend(kept);
    }

    #[cfg(test)]
    pub(crate) fn specs(&self, index: usize) -> &[ImageSpec] {
        self.blocks
            .get(index)
            .map_or(&[], |block| block.parsed.images.as_slice())
    }
}

pub(super) struct Swap {
    from: String,
    to: String,
}

pub(super) fn swaps(before: &[ImageSpec], after: &[ImageSpec]) -> Vec<Swap> {
    before
        .iter()
        .zip(after)
        .filter(|(before, after)| before.src != after.src)
        .map(|(before, after)| Swap {
            from: before.src.clone(),
            to: after.src.clone(),
        })
        .collect()
}

pub(crate) fn fit(size: Size, room: f32) -> Size {
    let width = size.width.max(1.0);
    let height = size.height.max(1.0);
    if width <= room || !room.is_finite() {
        return Size::new(width, height);
    }
    let room = room.max(1.0);
    Size::new(room, (height * room / width).max(1.0))
}

#[cfg(test)]
mod tests {
    use iced::Size;

    use super::words::Failure;
    use super::{ImageSpec, PLACEHOLDER, PLACEHOLDER_GLYPHS, fit};

    fn spec(width: Option<f32>, height: Option<f32>) -> ImageSpec {
        ImageSpec {
            src: "a.png".to_owned(),
            alt: "圖說".to_owned(),
            width,
            height,
        }
    }

    #[test]
    fn placeholder_is_zero_width_spaces_around_fixed_glyphs() {
        let inner = PLACEHOLDER.trim_matches('\u{200B}');
        assert_eq!(inner.len(), usize::from(PLACEHOLDER_GLYPHS));
        assert!(inner.chars().all(|ch| ch == '0'));
    }

    #[test]
    fn attributes_override_natural_size_keeping_ratio_when_one_is_given() {
        let natural = Size::new(400.0, 200.0);
        assert_eq!(spec(None, None).sized(natural), natural);
        assert_eq!(
            spec(Some(100.0), None).sized(natural),
            Size::new(100.0, 50.0)
        );
        assert_eq!(
            spec(None, Some(50.0)).sized(natural),
            Size::new(100.0, 50.0)
        );
        assert_eq!(
            spec(Some(30.0), Some(90.0)).sized(natural),
            Size::new(30.0, 90.0)
        );
    }

    #[test]
    fn fit_shrinks_wide_images_proportionally_and_never_enlarges() {
        assert_eq!(fit(Size::new(100.0, 50.0), 600.0), Size::new(100.0, 50.0));
        assert_eq!(
            fit(Size::new(1200.0, 600.0), 600.0),
            Size::new(600.0, 300.0)
        );
        assert_eq!(fit(Size::new(0.0, 0.0), 600.0), Size::new(1.0, 1.0));
    }

    #[test]
    fn label_names_alt_and_reason() {
        assert_eq!(
            spec(None, None).label(Failure::NotFound),
            "圖說（找不到檔案）"
        );
        let mut nameless = spec(None, None);
        nameless.alt = " ".to_owned();
        assert_eq!(nameless.label(Failure::NotFound), "圖片（找不到檔案）");
    }
}
