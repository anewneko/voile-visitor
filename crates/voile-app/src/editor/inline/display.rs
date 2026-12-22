use std::ops::Range;

use super::markup::{Markup, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Text,
    Marker,
    Hidden,
    Atomic,
    Preedit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chunk {
    pub display: Range<usize>,
    pub source: Range<usize>,
    pub style: Style,
    pub part: Part,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bias {
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Display {
    pub text: String,
    pub chunks: Vec<Chunk>,
}

impl Display {
    pub(crate) fn build(source: &str, markup: &Markup, cursor: Option<usize>) -> Self {
        let revealed: Vec<&Range<usize>> = markup
            .spans
            .iter()
            .filter(|span| cursor.is_some_and(|at| span.start <= at && at <= span.end))
            .collect();
        let mut display = Self::default();
        let mut at = 0;
        for run in &markup.runs {
            display.gap(source, markup, &revealed, at..run.source.start);
            let part = if run.is_verbatim(source) {
                Part::Text
            } else {
                Part::Atomic
            };
            display.push(&run.shown, run.source.clone(), run.style, part);
            at = run.source.end;
        }
        display.gap(source, markup, &revealed, at..source.len());
        display
    }

    fn gap(
        &mut self,
        source: &str,
        markup: &Markup,
        revealed: &[&Range<usize>],
        gap: Range<usize>,
    ) {
        let mut start = gap.start;
        while start < gap.end {
            let span = markup.outer_span(start);
            let end = match span {
                Some(span) => span.end.min(gap.end),
                None => markup
                    .spans
                    .iter()
                    .map(|span| span.start)
                    .filter(|&begin| begin > start)
                    .min()
                    .map_or(gap.end, |begin| begin.min(gap.end)),
            };
            let range = start..end;
            let shown = &source[range.clone()];
            let marker = Style {
                private: markup.is_private(&range),
                ..Style::default()
            };
            match span {
                None => self.push(shown, range, Style::default(), Part::Text),
                Some(span) if revealed.contains(&span) => {
                    self.push(shown, range, marker, Part::Marker);
                }
                Some(_) => self.push("", range, Style::default(), Part::Hidden),
            }
            start = end;
        }
    }

    fn push(&mut self, shown: &str, source: Range<usize>, style: Style, part: Part) {
        let start = self.text.len();
        self.text.push_str(shown);
        self.chunks.push(Chunk {
            display: start..self.text.len(),
            source,
            style,
            part,
        });
    }

    pub(crate) fn display_of(&self, offset: usize) -> usize {
        for chunk in &self.chunks {
            if chunk.part == Part::Preedit || offset >= chunk.source.end {
                continue;
            }
            return match chunk.part {
                Part::Text | Part::Marker => {
                    chunk.display.start + offset.saturating_sub(chunk.source.start)
                }
                Part::Atomic if offset > chunk.source.start => chunk.display.end,
                _ => chunk.display.start,
            };
        }
        self.text.len()
    }

    pub(crate) fn source_of(&self, display: usize, bias: Bias) -> usize {
        let mut candidates = Vec::new();
        for chunk in &self.chunks {
            if display < chunk.display.start || display > chunk.display.end {
                continue;
            }
            match chunk.part {
                Part::Text | Part::Marker => {
                    candidates.push(chunk.source.start + (display - chunk.display.start));
                }
                Part::Hidden => candidates.extend([chunk.source.start, chunk.source.end]),
                Part::Atomic if display == chunk.display.end => candidates.push(chunk.source.end),
                Part::Atomic => candidates.push(chunk.source.start),
                Part::Preedit => {}
            }
        }
        let pick = match bias {
            Bias::Before => candidates.iter().min(),
            Bias::After => candidates.iter().max(),
        };
        pick.copied().unwrap_or_default()
    }

    pub(crate) fn char_source(&self, display: Range<usize>) -> Option<Range<usize>> {
        let chunk = self.chunks.iter().find(|chunk| {
            !matches!(chunk.part, Part::Hidden | Part::Preedit)
                && chunk.display.start <= display.start
                && display.end <= chunk.display.end
        })?;
        Some(match chunk.part {
            Part::Text | Part::Marker => {
                let start = chunk.source.start + (display.start - chunk.display.start);
                start..start + display.len()
            }
            _ => chunk.source.clone(),
        })
    }

    pub(crate) fn with_preedit(&self, cursor: usize, preedit: &str) -> Self {
        let shift = preedit.len();
        let at = self.display_of(cursor);
        let mut chunks = Vec::with_capacity(self.chunks.len() + 2);
        let mut pending = true;
        for chunk in &self.chunks {
            if pending && chunk.source.start >= cursor {
                chunks.push(preedit_chunk(at, shift));
                pending = false;
            }
            if pending && chunk.source.start < cursor && cursor < chunk.source.end {
                let split = cursor - chunk.source.start;
                chunks.push(Chunk {
                    display: chunk.display.start..chunk.display.start + split,
                    source: chunk.source.start..cursor,
                    ..chunk.clone()
                });
                chunks.push(preedit_chunk(at, shift));
                chunks.push(Chunk {
                    display: at + shift..chunk.display.end + shift,
                    source: cursor..chunk.source.end,
                    ..chunk.clone()
                });
                pending = false;
                continue;
            }
            let display = if pending {
                chunk.display.clone()
            } else {
                chunk.display.start + shift..chunk.display.end + shift
            };
            chunks.push(Chunk {
                display,
                ..chunk.clone()
            });
        }
        if pending {
            chunks.push(preedit_chunk(at, shift));
        }
        let mut text = self.text.clone();
        text.insert_str(at, preedit);
        Self { text, chunks }
    }
}

fn preedit_chunk(at: usize, len: usize) -> Chunk {
    Chunk {
        display: at..at + len,
        source: 0..0,
        style: Style::default(),
        part: Part::Preedit,
    }
}
