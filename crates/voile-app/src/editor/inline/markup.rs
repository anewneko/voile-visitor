use std::ops::Range;

use pulldown_cmark::{BrokenLink, CowStr, Event, Parser, Tag};
use voile_core::document::BlockKind;
use voile_core::privacy::{self, CLOSE_SENTINEL, OPEN_SENTINEL, PrivateSpan};

use crate::render::{Context, Exposure, Privacy, markdown_options};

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
    pub privacy: Privacy,
    pub kind: Kind,
    pub link: Option<usize>,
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
    pub links: Vec<String>,
    private: Vec<PrivateSpan>,
    exposure: Exposure,
}

impl Markup {
    pub(crate) fn parse(source: &str, context: &Context) -> Self {
        let callback = |link: BrokenLink<'_>| {
            context
                .reference(&link.reference)
                .map(|dest| (CowStr::from(dest.to_owned()), CowStr::from("")))
        };
        let options = markdown_options(BlockKind::Paragraph);
        let marked = privacy::mark_private(source);
        let parser = Parser::new_with_broken_link_callback(&marked, options, Some(callback));
        let mut builder = Builder {
            exposure: Exposure::of(source),
            ..Builder::default()
        };
        for (event, range) in parser.into_offset_iter() {
            if let Event::Text(text) = &event
                && builder.verbatim.is_none()
                && marked.get(range.clone()) == Some(text.as_ref())
            {
                builder.text(source, text, range.start);
            } else {
                builder.event(source, event, range);
            }
        }
        builder.runs.sort_by_key(|run| run.source.start);
        let mut markup = Self {
            runs: builder.runs,
            spans: builder.spans,
            links: builder.links,
            private: privacy::private_spans(source),
            exposure: builder.exposure,
        };
        markup.add_private();
        markup.add_escapes(source);
        markup.add_structure(source.len());
        markup
    }

    fn add_private(&mut self) {
        for run in &mut self.runs {
            run.style.privacy = privacy_of(&self.private, &self.exposure, &run.source);
        }
        for private in &self.private {
            let mut outer = private.outer().to_range();
            let covered = |span: &Range<usize>| span.start <= outer.start && outer.end <= span.end;
            if self.spans.iter().any(covered) {
                continue;
            }
            self.spans.sort_by_key(|span| span.start);
            self.spans.retain(|span| {
                let apart = span.end <= outer.start || outer.end <= span.start;
                if !apart {
                    outer = outer.start.min(span.start)..outer.end.max(span.end);
                }
                apart
            });
            self.spans.push(outer);
        }
    }

    pub(crate) fn privacy(&self, range: &Range<usize>) -> Privacy {
        privacy_of(&self.private, &self.exposure, range)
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
}

#[derive(Default)]
struct Builder {
    runs: Vec<Run>,
    spans: Vec<Range<usize>>,
    links: Vec<String>,
    open: Vec<(Tag<'static>, Option<usize>)>,
    verbatim: Option<(usize, Range<usize>)>,
    exposure: Exposure,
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

    fn text(&mut self, source: &str, marked: &str, start: usize) {
        let mut next = start;
        for part in marked.split_inclusive([OPEN_SENTINEL, CLOSE_SENTINEL]) {
            let at = next;
            next += part.len();
            let shown = part.trim_end_matches([OPEN_SENTINEL, CLOSE_SENTINEL]);
            for range in self.exposure.split(at..at + shown.len()) {
                self.push(range.clone(), source[range].to_owned(), self.style());
            }
        }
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

fn privacy_of(private: &[PrivateSpan], exposure: &Exposure, range: &Range<usize>) -> Privacy {
    let is_private = private.iter().any(|span| {
        let content = span.content();
        content.start <= range.start && range.end <= content.end
    });
    if is_private {
        Privacy::Private
    } else if exposure.covers(range) {
        Privacy::Exposed
    } else {
        Privacy::None
    }
}

fn is_inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
    )
}
