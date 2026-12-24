mod picture;

use pulldown_cmark::Event;

use super::{Builder, Parsed};
use crate::render::model::{Node, Run};
use crate::render::picture::ImageSpec;
use picture::Candidate;

const WRAPPERS: [&str; 5] = ["p", "div", "center", "span", "br"];

impl Builder<'_> {
    pub(super) fn open_image(&mut self, src: &str) {
        if self.image.is_none() {
            self.image = Some(ImageSpec {
                src: src.to_owned(),
                alt: String::new(),
                width: None,
                height: None,
            });
            self.image_depth = 0;
        }
        self.image_depth += 1;
    }

    pub(super) fn close_image(&mut self) {
        self.image_depth = self.image_depth.saturating_sub(1);
        if self.image_depth > 0 {
            return;
        }
        if let Some(spec) = self.image.take() {
            self.push_image(spec);
        }
    }

    pub(super) fn push_image(&mut self, spec: ImageSpec) {
        self.images.push(spec);
        self.inlines.image(self.images.len() - 1);
    }

    pub(super) fn alt_text(&mut self, event: &Event<'_>) -> bool {
        let Some(spec) = &mut self.image else {
            return false;
        };
        match event {
            Event::Text(text) | Event::Code(text) => spec.alt.push_str(text),
            Event::SoftBreak | Event::HardBreak => spec.alt.push(' '),
            _ => return false,
        }
        true
    }

    pub(super) fn inline_html_image(&mut self, html: &str) -> bool {
        let tags = tags(html);
        let [Tag::Image(spec)] = tags.as_slice() else {
            return false;
        };
        self.push_image(spec.clone());
        true
    }

    pub(super) fn html_block_images(&mut self, html: &str) -> Option<Vec<Run>> {
        let tags = picture::choose(tags(html), self.dark);
        if !tags.iter().any(|tag| matches!(tag, Tag::Image(_)))
            || tags.iter().any(|tag| matches!(tag, Tag::Other))
        {
            return None;
        }
        let mut link = None;
        let mut first = true;
        for tag in tags {
            match tag {
                Tag::Image(spec) => {
                    if !first {
                        self.inlines.text(" ");
                    }
                    first = false;
                    self.push_image(spec);
                }
                Tag::Anchor(Some(href)) => {
                    self.links.push(href);
                    link = Some(self.links.len() - 1);
                    self.inlines.links.push(self.links.len() - 1);
                }
                Tag::Anchor(None) => {
                    if link.take().is_some() {
                        let _ = self.inlines.links.pop();
                    }
                }
                Tag::Wrapper
                | Tag::PictureStart
                | Tag::PictureEnd
                | Tag::Source(_)
                | Tag::Other => {}
            }
        }
        if link.is_some() {
            let _ = self.inlines.links.pop();
        }
        Some(self.inlines.take())
    }
}

pub(super) fn html(html: &str, mut builder: Builder<'_>) -> Option<Parsed> {
    let runs = builder.html_block_images(html)?;
    builder.push_node(Node::Paragraph(runs));
    Some(builder.finish())
}

pub(super) fn is_line_break(html: &str) -> bool {
    let tag: String = html
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    matches!(tag.as_str(), "<br>" | "<br/>")
}

#[derive(Debug, Clone, PartialEq)]
enum Tag {
    Image(ImageSpec),
    Anchor(Option<String>),
    Wrapper,
    PictureStart,
    PictureEnd,
    Source(Option<Candidate>),
    Other,
}

fn tags(html: &str) -> Vec<Tag> {
    let mut found = Vec::new();
    let mut rest = html;
    loop {
        let trimmed = rest.trim_start();
        if trimmed.is_empty() {
            return found;
        }
        let Some(body) = trimmed.strip_prefix('<') else {
            found.push(Tag::Other);
            return found;
        };
        let Some(end) = tag_end(body) else {
            found.push(Tag::Other);
            return found;
        };
        found.push(classify(&body[..end]));
        rest = &body[end + 1..];
    }
}

fn tag_end(body: &str) -> Option<usize> {
    let mut quote = None;
    for (index, ch) in body.char_indices() {
        match (quote, ch) {
            (None, '"' | '\'') => quote = Some(ch),
            (Some(open), _) if open == ch => quote = None,
            (None, '>') => return Some(index),
            _ => {}
        }
    }
    None
}

fn classify(tag: &str) -> Tag {
    let tag = tag.trim().trim_end_matches('/').trim_end();
    let (closing, tag) = match tag.strip_prefix('/') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, tag),
    };
    let name_end = tag.find(|ch: char| ch.is_whitespace()).unwrap_or(tag.len());
    let name = tag[..name_end].to_ascii_lowercase();
    let attributes = attributes(&tag[name_end..]);
    let attribute = |key: &str| {
        attributes
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.clone())
    };
    match name.as_str() {
        "img" if !closing => match attribute("src") {
            Some(src) => Tag::Image(ImageSpec {
                src,
                alt: attribute("alt").unwrap_or_default(),
                width: attribute("width").and_then(|value| pixels(&value)),
                height: attribute("height").and_then(|value| pixels(&value)),
            }),
            None => Tag::Other,
        },
        "a" if closing => Tag::Anchor(None),
        "a" => Tag::Anchor(attribute("href")),
        "picture" if closing => Tag::PictureEnd,
        "picture" => Tag::PictureStart,
        "source" if !closing => Tag::Source(match (attribute("media"), attribute("type")) {
            (Some(media), None) => {
                attribute("srcset").and_then(|srcset| Candidate::new(&media, &srcset))
            }
            _ => None,
        }),
        name if WRAPPERS.contains(&name) => Tag::Wrapper,
        _ => Tag::Other,
    }
}

fn attributes(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let name_end = rest
            .find(|ch: char| ch.is_whitespace() || ch == '=')
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_owned();
        rest = rest[name_end..].trim_start();
        let Some(after) = rest.strip_prefix('=') else {
            if name.is_empty() {
                break;
            }
            found.push((name, String::new()));
            continue;
        };
        let after = after.trim_start();
        let (value, remaining) = if let Some(quote @ ('"' | '\'')) = after.chars().next() {
            let inner = &after[1..];
            let close = inner.find(quote).unwrap_or(inner.len());
            (&inner[..close], inner.get(close + 1..).unwrap_or(""))
        } else {
            let end = after.find(char::is_whitespace).unwrap_or(after.len());
            (&after[..end], &after[end..])
        };
        found.push((name, decode_entities(value)));
        rest = remaining.trim_start();
    }
    found
}

fn decode_entities(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn pixels(value: &str) -> Option<f32> {
    let value = value.trim();
    let number = value.strip_suffix("px").unwrap_or(value).trim();
    number
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite() && *number > 0.0)
}

#[cfg(test)]
mod tests {
    use super::{Tag, tags};
    use crate::render::picture::ImageSpec;

    fn image(src: &str, alt: &str, width: Option<f32>, height: Option<f32>) -> Tag {
        Tag::Image(ImageSpec {
            src: src.to_owned(),
            alt: alt.to_owned(),
            width,
            height,
        })
    }

    #[test]
    fn reads_src_alt_and_pixel_sizes_from_img_tags() {
        assert_eq!(
            tags(r#"<img src="a b.png" alt='圖 "說"' width="120" height=40px>"#),
            [image("a b.png", "圖 \"說\"", Some(120.0), Some(40.0))]
        );
        assert_eq!(
            tags("<IMG SRC=x.svg WIDTH=50%/>"),
            [image("x.svg", "", None, None)]
        );
        assert_eq!(
            tags(r#"<img src="a.png?x=1&amp;y=2">"#),
            [image("a.png?x=1&y=2", "", None, None)]
        );
    }

    #[test]
    fn recognizes_links_wrappers_and_other_markup() {
        assert_eq!(
            tags(r#"<p align="center"><a href="b.md"><img src="a.png"></a></p>"#),
            [
                Tag::Wrapper,
                Tag::Anchor(Some("b.md".to_owned())),
                image("a.png", "", None, None),
                Tag::Anchor(None),
                Tag::Wrapper,
            ]
        );
        assert_eq!(tags("<img alt=x>"), [Tag::Other]);
        assert_eq!(tags("<table>"), [Tag::Other]);
        assert_eq!(
            tags("<img src=a.png> 文字"),
            [image("a.png", "", None, None), Tag::Other]
        );
        assert_eq!(tags("<!-- 註解 -->"), [Tag::Other]);
    }
}
