use std::ops::Range;

use pulldown_cmark::{BrokenLink, CowStr, Event, Parser, Tag};
use voile_core::document::BlockKind;

use crate::render::{Context, markdown_options};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Kind {
    #[default]
    Text,
    Code,
    Footnote,
    Faded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Style {
    pub strong: bool,
    pub emphasis: bool,
    pub strikethrough: bool,
    pub kind: Kind,
    pub link: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decoration {
    Strong,
    Emphasis,
    Strikethrough,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Styled {
    pub decoration: Decoration,
    pub outer: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    pub source: Range<usize>,
    pub shown: String,
    pub style: Style,
}

impl Run {
    pub(crate) fn is_verbatim(&self, source: &str) -> bool {
        source.get(self.source.clone()) == Some(self.shown.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Markup {
    pub runs: Vec<Run>,
    pub spans: Vec<Range<usize>>,
    pub styled: Vec<Styled>,
    pub links: Vec<String>,
}

impl Markup {
    pub(crate) fn parse(source: &str, context: &Context) -> Self {
        let callback = |link: BrokenLink<'_>| {
            context
                .reference(&link.reference)
                .map(|dest| (CowStr::from(dest.to_owned()), CowStr::from("")))
        };
        let options = markdown_options(BlockKind::Paragraph);
        let parser = Parser::new_with_broken_link_callback(source, options, Some(callback));
        let mut builder = Builder::default();
        for (event, range) in parser.into_offset_iter() {
            builder.event(source, event, range);
        }
        builder.runs.sort_by_key(|run| run.source.start);
        let mut markup = Self {
            runs: builder.runs,
            spans: builder.spans,
            styled: builder.styled,
            links: builder.links,
        };
        markup.add_escapes(source);
        markup.add_structure(source.len());
        markup
    }

    fn add_escapes(&mut self, source: &str) {
        let mut at = 0;
        let mut found = Vec::new();
        for run in &self.runs {
            let gap = at..run.source.start;
            at = run.source.end;
            if gap.len() != 1
                || &source[gap.clone()] != "\\"
                || self.outer_span(gap.start).is_some()
            {
                continue;
            }
            let escaped = source[run.source.start..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
            found.push(gap.start..run.source.start + escaped);
        }
        self.spans.extend(found);
        self.spans.sort_by_key(|span| span.start);
    }

    fn add_structure(&mut self, len: usize) {
        let mut covered: Vec<Range<usize>> = self
            .runs
            .iter()
            .map(|run| run.source.clone())
            .chain(self.spans.iter().cloned())
            .filter(|range| !range.is_empty())
            .collect();
        covered.sort_by_key(|range| range.start);
        let mut at = 0;
        let mut found = Vec::new();
        for range in covered {
            if range.start > at {
                found.push(at..range.start);
            }
            at = at.max(range.end);
        }
        if at < len {
            found.push(at..len);
        }
        self.spans.extend(found);
        self.spans.sort_by_key(|span| span.start);
    }

    pub(crate) fn outer_span(&self, at: usize) -> Option<&Range<usize>> {
        self.spans
            .iter()
            .find(|span| span.start <= at && at < span.end)
    }

    pub(crate) fn outers(&self, decoration: Decoration) -> Vec<Range<usize>> {
        self.styled
            .iter()
            .filter(|styled| styled.decoration == decoration)
            .map(|styled| styled.outer.clone())
            .collect()
    }
}

#[derive(Default)]
struct Builder {
    runs: Vec<Run>,
    spans: Vec<Range<usize>>,
    styled: Vec<Styled>,
    links: Vec<String>,
    open: Vec<(Tag<'static>, Option<usize>)>,
    verbatim: Option<(usize, Range<usize>)>,
}

impl Builder {
    fn style(&self) -> Style {
        let mut style = Style::default();
        for (tag, link) in &self.open {
            match tag {
                Tag::Strong => style.strong = true,
                Tag::Emphasis => style.emphasis = true,
                Tag::Strikethrough => style.strikethrough = true,
                Tag::Link { .. } => style.link = *link,
                _ => {}
            }
        }
        style
    }

    fn outermost(&self) -> bool {
        self.open.iter().all(|(open, _)| !is_inline(open))
    }

    fn event(&mut self, source: &str, event: Event<'_>, range: Range<usize>) {
        if let Some((depth, whole)) = &mut self.verbatim {
            match event {
                Event::Start(_) => *depth += 1,
                Event::End(_) if *depth == 0 => {
                    let whole = whole.clone();
                    self.verbatim = None;
                    self.faded(source, whole, Kind::Faded);
                }
                Event::End(_) => *depth -= 1,
                _ => {}
            }
            return;
        }
        match event {
            Event::Start(Tag::Image { .. }) => self.verbatim = Some((0, range)),
            Event::Start(tag) => self.start(tag.into_static(), range),
            Event::End(_) => {
                self.open.pop();
            }
            Event::Text(text) => self.push(range, text.into_string(), self.style()),
            Event::InlineHtml(_) | Event::Html(_) => self.faded(source, range, Kind::Faded),
            Event::FootnoteReference(_) => self.faded(source, range, Kind::Footnote),
            Event::Code(text) => self.code(source, &text, range),
            Event::SoftBreak | Event::HardBreak => {
                let newline = source[range.clone()]
                    .find(['\n', '\r'])
                    .map_or(range.start, |at| range.start + at);
                let ending = newline..range.end;
                if newline > range.start {
                    self.spans.push(range.start..newline);
                }
                self.push(ending, "\n".to_owned(), self.style());
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'static>, range: Range<usize>) {
        if is_inline(&tag) && self.outermost() {
            self.spans.push(range.clone());
        }
        let decoration = match &tag {
            Tag::Strong => Some(Decoration::Strong),
            Tag::Emphasis => Some(Decoration::Emphasis),
            Tag::Strikethrough => Some(Decoration::Strikethrough),
            _ => None,
        };
        if let Some(decoration) = decoration {
            self.styled.push(Styled {
                decoration,
                outer: range,
            });
        }
        let link = if let Tag::Link { dest_url, .. } = &tag {
            self.links.push(dest_url.to_string());
            Some(self.links.len() - 1)
        } else {
            None
        };
        self.open.push((tag, link));
    }

    fn faded(&mut self, source: &str, range: Range<usize>, kind: Kind) {
        let style = Style {
            kind,
            ..self.style()
        };
        self.push(range.clone(), source[range].to_owned(), style);
    }

    fn code(&mut self, source: &str, text: &str, range: Range<usize>) {
        if self.outermost() {
            self.spans.push(range.clone());
        }
        let fence = source[range.clone()]
            .bytes()
            .take_while(|&byte| byte == b'`')
            .count();
        let inner = range.start + fence..range.end - fence;
        let body = &source[inner.clone()];
        let inner = match body.find(text) {
            Some(at) if !text.is_empty() => inner.start + at..inner.start + at + text.len(),
            _ => inner,
        };
        let style = Style {
            kind: Kind::Code,
            ..self.style()
        };
        self.push(inner, text.to_owned(), style);
    }

    fn push(&mut self, source: Range<usize>, shown: String, style: Style) {
        self.runs.push(Run {
            source,
            shown,
            style,
        });
    }
}

fn is_inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
    )
}
