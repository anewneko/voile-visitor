use super::Tag;
use crate::render::picture::ImageSpec;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Candidate {
    pub dark: bool,
    pub src: String,
}

impl Candidate {
    pub(super) fn new(media: &str, srcset: &str) -> Option<Self> {
        let dark = scheme(media)?;
        let src = first_url(srcset)?.to_owned();
        Some(Self { dark, src })
    }
}

fn scheme(media: &str) -> Option<bool> {
    let media: String = media.split_whitespace().collect();
    match media.to_ascii_lowercase().as_str() {
        "(prefers-color-scheme:dark)" => Some(true),
        "(prefers-color-scheme:light)" => Some(false),
        _ => None,
    }
}

fn first_url(srcset: &str) -> Option<&str> {
    srcset
        .split_whitespace()
        .map(|part| part.trim_matches(','))
        .find(|url| !url.is_empty())
}

pub(super) fn choose(tags: Vec<Tag>, dark: bool) -> Vec<Tag> {
    let mut chosen = Vec::new();
    let mut tags = tags.into_iter();
    while let Some(tag) = tags.next() {
        chosen.push(match tag {
            Tag::PictureStart => picture(&mut tags, dark).map_or(Tag::Other, Tag::Image),
            Tag::PictureEnd | Tag::Source(_) => Tag::Other,
            tag => tag,
        });
    }
    chosen
}

fn picture(tags: &mut impl Iterator<Item = Tag>, dark: bool) -> Option<ImageSpec> {
    let mut src = None;
    let mut image = None;
    for tag in tags {
        match tag {
            Tag::Source(candidate) if image.is_none() => {
                src = src.or(candidate
                    .filter(|candidate| candidate.dark == dark)
                    .map(|candidate| candidate.src));
            }
            Tag::Source(_) => {}
            Tag::Image(spec) if image.is_none() => image = Some(spec),
            Tag::PictureEnd => {
                let spec = image?;
                return Some(ImageSpec {
                    src: src.unwrap_or(spec.src),
                    ..spec
                });
            }
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::{Tag, tags};
    use super::choose;

    fn sources(html: &str, dark: bool) -> Option<Vec<String>> {
        choose(tags(html), dark)
            .into_iter()
            .filter(|tag| *tag != Tag::Wrapper)
            .map(|tag| match tag {
                Tag::Image(spec) => Some(spec.src),
                _ => None,
            })
            .collect()
    }

    fn both(html: &str) -> [Option<String>; 2] {
        [false, true].map(|dark| sources(html, dark).map(|sources| sources.join("、")))
    }

    fn shows(light: &str, dark: &str) -> [Option<String>; 2] {
        [Some(light.to_owned()), Some(dark.to_owned())]
    }

    #[test]
    fn the_first_source_matching_the_theme_replaces_the_image_address() {
        assert_eq!(
            both(
                "<picture>\n<source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png\">\n\
                 <source media=\"(prefers-color-scheme: light)\" srcset=\"l.png\">\n\
                 <source media=\"(prefers-color-scheme: dark)\" srcset=\"later.png\">\n\
                 <img src=\"x.png\">\n</picture>"
            ),
            shows("l.png", "d.png")
        );
        assert_eq!(
            both(
                "<PICTURE><SOURCE srcset='d.png' media='( Prefers-Color-Scheme:DARK )' />\
                 <IMG src=x.png /></PICTURE>"
            ),
            shows("x.png", "d.png")
        );
    }

    #[test]
    fn sources_with_other_conditions_are_ignored() {
        for source in [
            "<source media=\"(min-width: 600px)\" srcset=\"d.png\">",
            "<source media=\"(prefers-color-scheme: dark) and (min-width: 600px)\" srcset=\"d.png\">",
            "<source type=\"image/webp\" srcset=\"d.webp\">",
            "<source media=\"(prefers-color-scheme: dark)\" type=\"image/webp\" srcset=\"d.webp\">",
            "<source srcset=\"d.png\">",
            "<source media=\"(prefers-color-scheme: dark)\">",
            "<source media=\"(prefers-color-scheme: dark)\" srcset=\" , \">",
        ] {
            let html = format!("<picture>{source}<img src=\"x.png\"></picture>");
            assert_eq!(both(&html), shows("x.png", "x.png"), "{source}");
        }
    }

    #[test]
    fn the_first_address_of_a_source_set_is_used() {
        for (srcset, first) in [
            ("a.png 1x, b.png 2x", "a.png"),
            ("a.png, b.png 2x", "a.png"),
            ("\n  a%20b.png 480w,\n  b.png 800w", "a%20b.png"),
        ] {
            let html = format!(
                "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"{srcset}\">\
                 <img src=\"x.png\" srcset=\"y.png 2x\"></picture>"
            );
            assert_eq!(both(&html), shows("x.png", first), "{srcset}");
        }
    }

    #[test]
    fn pictures_without_a_single_plain_image_are_not_images() {
        let source = "<source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png\">";
        for html in [
            format!("<picture>{source}</picture>"),
            format!("<picture>{source}文字<img src=\"x.png\"></picture>"),
            format!("<picture>{source}<b><img src=\"x.png\"></b></picture>"),
            format!("<picture>{source}<img src=\"x.png\">"),
            format!("<picture><picture>{source}<img src=\"x.png\"></picture></picture>"),
            format!("{source}<img src=\"x.png\">"),
            "<img src=\"x.png\"></picture>".to_owned(),
        ] {
            assert_eq!(both(&html), [None, None], "{html}");
        }
    }
}
