use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

#[expect(
    clippy::struct_excessive_bools,
    reason = "樣式是互相獨立的開關，對應 Markdown 可以疊加的行內樣式"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Style {
    pub strong: bool,
    pub emphasis: bool,
    pub code: bool,
    pub link: bool,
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
}

impl Markup {
    pub(crate) fn parse(source: &str) -> Self {
        let mut builder = Builder::default();
        for (event, range) in Parser::new_ext(source, Options::empty()).into_offset_iter() {
            builder.event(source, event, range);
        }
        builder.runs.sort_by_key(|run| run.source.start);
        let mut markup = Self {
            runs: builder.runs,
            spans: builder.spans,
        };
        markup.add_escapes(source);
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
    open: Vec<(Tag<'static>, Range<usize>)>,
}

impl Builder {
    fn style(&self) -> Style {
        let mut style = Style::default();
        for (tag, _) in &self.open {
            match tag {
                Tag::Strong => style.strong = true,
                Tag::Emphasis => style.emphasis = true,
                Tag::Link { .. } | Tag::Image { .. } => style.link = true,
                _ => {}
            }
        }
        style
    }

    fn event(&mut self, source: &str, event: Event<'_>, range: Range<usize>) {
        match event {
            Event::Start(tag) => {
                let tag = tag.into_static();
                if is_inline(&tag) && self.open.iter().all(|(open, _)| !is_inline(open)) {
                    self.spans.push(range.clone());
                }
                self.open.push((tag, range));
            }
            Event::End(_) => {
                self.open.pop();
            }
            Event::Text(text) | Event::InlineHtml(text) | Event::Html(text) => {
                self.push(range, text.into_string(), self.style());
            }
            Event::Code(text) => self.code(source, &text, range),
            Event::SoftBreak | Event::HardBreak => {
                self.push(range, "\n".to_owned(), self.style());
            }
            _ => {}
        }
    }

    fn code(&mut self, source: &str, text: &str, range: Range<usize>) {
        if self.open.iter().all(|(open, _)| !is_inline(open)) {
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
            code: true,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(markup: &Markup) -> Vec<(&str, Style)> {
        markup
            .runs
            .iter()
            .map(|run| (run.shown.as_str(), run.style))
            .collect()
    }

    #[test]
    fn runs_keep_their_source_ranges_and_styles() {
        let source = "前**粗**與*斜*、`code` 和 [連結](a.md)。";
        let markup = Markup::parse(source);
        let bold = Style {
            strong: true,
            ..Style::default()
        };
        let texts = shown(&markup);
        assert!(texts.contains(&("粗", bold)), "{texts:?}");
        for run in &markup.runs {
            assert!(run.is_verbatim(source), "{run:?}");
        }
        assert_eq!(markup.spans.len(), 4);
        let code = markup.runs.iter().find(|run| run.style.code).unwrap();
        assert_eq!(&source[code.source.clone()], "code");
    }

    #[test]
    fn entities_are_runs_whose_text_differs_from_the_source() {
        let source = "a &amp; b";
        let markup = Markup::parse(source);
        let entity = markup
            .runs
            .iter()
            .find(|run| !run.is_verbatim(source))
            .unwrap();
        assert_eq!(entity.shown, "&");
        assert_eq!(&source[entity.source.clone()], "&amp;");
    }

    #[test]
    fn escapes_become_spans_of_their_own() {
        let markup = Markup::parse(r"a\*b");
        assert_eq!(markup.spans, vec![1..3]);
    }

    #[test]
    fn nested_styles_form_one_outer_span() {
        let source = "x ***粗斜*** y";
        let markup = Markup::parse(source);
        assert_eq!(markup.spans, vec![2..14]);
        let inner = markup.runs.iter().find(|run| run.shown == "粗斜").unwrap();
        assert!(inner.style.strong && inner.style.emphasis);
    }
}
