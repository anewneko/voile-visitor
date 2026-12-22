use pulldown_cmark::{Event, Options, Parser, Tag};

use crate::document::SourceRange;
use crate::privacy::{self, PrivateSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Strong,
    Emphasis,
    Other,
}

#[derive(Debug, Default)]
pub(crate) struct Elements {
    pub(crate) content: Vec<SourceRange>,
    pub(crate) code: Vec<SourceRange>,
    pub(crate) inline: Vec<(Kind, SourceRange)>,
    pub(crate) private: Vec<PrivateSpan>,
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
}

impl Elements {
    pub(crate) fn parse(text: &str) -> Self {
        let marked = privacy::mark_private(text);
        let mut elements = Self {
            private: privacy::private_spans(text),
            ..Self::default()
        };
        let mut raw = 0usize;
        for (event, range) in Parser::new_ext(&marked, options()).into_offset_iter() {
            let range = SourceRange::from(range);
            match event {
                Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::MetadataBlock(_)) => {
                    raw += 1;
                }
                Event::End(
                    pulldown_cmark::TagEnd::CodeBlock
                    | pulldown_cmark::TagEnd::HtmlBlock
                    | pulldown_cmark::TagEnd::MetadataBlock(_),
                ) => raw = raw.saturating_sub(1),
                _ if raw > 0 => {}
                Event::Start(tag) => {
                    if let Some(kind) = inline_kind(&tag) {
                        elements.content.push(range);
                        elements.inline.push((kind, range));
                    }
                }
                Event::Code(_) => {
                    elements.content.push(range);
                    elements.code.push(range);
                    elements.inline.push((Kind::Other, range));
                }
                Event::Text(_) | Event::InlineHtml(_) | Event::FootnoteReference(_) => {
                    elements.content.push(range);
                }
                _ => {}
            }
        }
        elements
    }

    pub(crate) fn styled(&self, kind: Kind) -> impl Iterator<Item = SourceRange> + '_ {
        self.inline
            .iter()
            .filter(move |(found, _)| *found == kind)
            .map(|(_, range)| *range)
    }
}

fn inline_kind(tag: &Tag<'_>) -> Option<Kind> {
    match tag {
        Tag::Strong => Some(Kind::Strong),
        Tag::Emphasis => Some(Kind::Emphasis),
        Tag::Strikethrough
        | Tag::Superscript
        | Tag::Subscript
        | Tag::Link { .. }
        | Tag::Image { .. } => Some(Kind::Other),
        _ => None,
    }
}

pub(crate) fn inside(inner: SourceRange, outer: SourceRange) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

pub(crate) fn crosses(piece: SourceRange, element: SourceRange) -> bool {
    piece.overlaps(element) && !inside(piece, element) && !inside(element, piece)
}
