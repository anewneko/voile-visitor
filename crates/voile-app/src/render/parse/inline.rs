use std::ops::Range;

use pulldown_cmark::Event;
use voile_core::privacy::{self, CLOSE_SENTINEL, OPEN_SENTINEL};

use crate::render::exposure::Exposure;
use crate::render::font::{self, Face, Spacing, Weighting};
use crate::render::model::{Highlight, Mark, Privacy, Run};
use crate::render::picture::PLACEHOLDER;

#[derive(Debug, Default)]
pub(super) struct Inlines {
    runs: Vec<Run>,
    pub strong: usize,
    pub heading: bool,
    pub emphasis: usize,
    pub strikethrough: usize,
    pub links: Vec<usize>,
    soft_break: bool,
    private: bool,
    exposure: Exposure,
    at: Range<usize>,
    exact: Option<usize>,
}

impl Inlines {
    pub fn new(source: &str) -> Self {
        Self {
            exposure: Exposure::of(source),
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    pub fn locate(&mut self, at: Range<usize>, event: &Event<'_>, source: &str) {
        let exact =
            matches!(event, Event::Text(text) if source.get(at.clone()) == Some(text.as_ref()));
        self.exact = exact.then_some(at.start);
        self.at = at;
    }

    pub fn take(&mut self) -> Vec<Run> {
        self.soft_break = false;
        self.private = false;
        std::mem::take(&mut self.runs)
    }

    pub fn text(&mut self, text: &str) {
        let Some(base) = self.exact else {
            self.push(&privacy::restore_markers(text), Mark::Plain);
            return;
        };
        let mut start = 0;
        let markers = text
            .char_indices()
            .filter(|(_, ch)| matches!(*ch, OPEN_SENTINEL | CLOSE_SENTINEL));
        for (index, marker) in markers {
            self.push_part(text, base, start..index);
            self.private = marker == OPEN_SENTINEL;
            start = index + marker.len_utf8();
        }
        self.push_part(text, base, start..text.len());
    }

    fn push_part(&mut self, text: &str, base: usize, part: Range<usize>) {
        for at in self.exposure.split(base + part.start..base + part.end) {
            let shown = privacy::restore_markers(&text[at.start - base..at.end - base]);
            self.at = at;
            self.push(&shown, Mark::Plain);
        }
    }

    pub fn faded(&mut self, text: &str) {
        self.push(text, Mark::Faded);
    }

    pub fn footnote_reference(&mut self, text: &str) {
        self.push(text, Mark::FootnoteReference);
    }

    pub fn image(&mut self, index: usize) {
        self.resolve_soft_break(PLACEHOLDER);
        let run = self.run(PLACEHOLDER, Face::Mono, Mark::Image(index));
        self.runs.push(run);
    }

    pub fn code(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.resolve_soft_break(text);
        let weighting = self.weighting();
        let segments: Vec<_> = font::segments(text, Spacing::Narrow).collect();
        let count = segments.len();
        for (index, (range, wide)) in segments.into_iter().enumerate() {
            let run = self.run(
                &text[range],
                font::code_face(weighting, wide),
                Mark::Code {
                    first: index == 0,
                    last: index + 1 == count,
                },
            );
            self.runs.push(run);
        }
    }

    pub fn soft_break(&mut self) {
        if !self.runs.is_empty() {
            self.soft_break = true;
        }
    }

    pub fn hard_break(&mut self) {
        self.soft_break = false;
        self.push("\n", Mark::Plain);
    }

    fn weighting(&self) -> Weighting {
        Weighting {
            strong: self.strong > 0,
            emphasis: self.emphasis > 0,
            heading: self.heading,
        }
    }

    fn push(&mut self, text: &str, mark: Mark) {
        if text.is_empty() {
            return;
        }
        self.resolve_soft_break(text);
        let weighting = self.weighting();
        for (range, wide) in font::segments(text, Spacing::FollowNeighbor) {
            let run = self.prose_run(&text[range], weighting, wide, mark);
            self.append(run);
        }
    }

    fn prose_run(&self, text: &str, weighting: Weighting, wide: bool, mark: Mark) -> Run {
        Run {
            accent: font::prose_accent(weighting, wide),
            ..self.run(text, font::prose_face(weighting, wide), mark)
        }
    }

    fn resolve_soft_break(&mut self, next: &str) {
        if !std::mem::take(&mut self.soft_break) {
            return;
        }
        let before = self.runs.last().and_then(|run| run.text.chars().last());
        let after = next.chars().next();
        let joins_wide_text =
            matches!((before, after), (Some(a), Some(b)) if font::is_wide(a) && font::is_wide(b));
        if !joins_wide_text {
            let weighting = self.weighting();
            let start = self.at.start..self.at.start;
            let run = Run {
                privacy: self.privacy(&start),
                source: start,
                ..self.prose_run(" ", weighting, false, Mark::Plain)
            };
            self.append(run);
        }
    }

    fn run(&self, text: &str, face: font::Face, mark: Mark) -> Run {
        Run {
            text: text.to_owned(),
            face,
            accent: false,
            mark,
            link: self.links.last().copied(),
            strikethrough: self.strikethrough > 0,
            highlight: Highlight::None,
            privacy: self.privacy(&self.at),
            source: self.at.clone(),
        }
    }

    fn privacy(&self, source: &Range<usize>) -> Privacy {
        if self.private {
            Privacy::Private
        } else if self.exposure.covers(source) {
            Privacy::Exposed
        } else {
            Privacy::None
        }
    }

    fn append(&mut self, run: Run) {
        if let Some(last) = self.runs.last_mut()
            && !matches!(last.mark, Mark::Code { .. } | Mark::Image(_))
            && last.face == run.face
            && last.accent == run.accent
            && last.mark == run.mark
            && last.link == run.link
            && last.strikethrough == run.strikethrough
            && last.privacy == run.privacy
        {
            last.text.push_str(&run.text);
            last.source =
                last.source.start.min(run.source.start)..last.source.end.max(run.source.end);
            return;
        }
        self.runs.push(run);
    }
}
