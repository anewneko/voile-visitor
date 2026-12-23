use iced::Point;
use iced::widget::text_editor::{Content, Cursor, Position};
use voile_core::document::{BlockKind, Document, SourceRange};

use super::inline::Inline;
use super::position::{self, LineSpan};
use super::session;
use crate::render::Context;

pub(super) enum Body {
    Source(Content),
    Inline(Box<Inline>),
}

pub(super) struct Session {
    pub range: SourceRange,
    pub body: Body,
    pub pending: Option<Point>,
    pub whole: Option<super::whole::Whole>,
}

impl Session {
    pub(super) fn new(
        document: &Document,
        range: SourceRange,
        cursor: Option<usize>,
        references: &Context,
        source: bool,
    ) -> Self {
        let text = &document.source()[range.to_range()];
        let relative = cursor.map(|at| at.saturating_sub(range.start).min(text.len()));
        let body = if !source && wants_inline(document, range) {
            Body::Inline(Box::new(Inline::new(
                text,
                references.clone(),
                document.line_ending(),
                relative,
            )))
        } else {
            let mut content = Content::with_text(text);
            let lines = position::lines(&content);
            content.move_to(Cursor {
                position: position::position_at(&lines, relative.unwrap_or(0)),
                selection: None,
            });
            Body::Source(content)
        };
        Self {
            range,
            body,
            pending: None,
            whole: None,
        }
    }

    pub(super) fn is_source(&self) -> bool {
        matches!(self.body, Body::Source(_))
    }

    pub(super) fn offset(&self) -> usize {
        match &self.body {
            Body::Source(content) => {
                position::offset_of(&position::lines(content), content.cursor().position)
            }
            Body::Inline(inline) => inline.cursor(),
        }
    }

    pub(super) fn lines(&self) -> Vec<LineSpan> {
        match &self.body {
            Body::Source(content) => position::lines(content),
            Body::Inline(inline) => position::lines_of(inline.source()),
        }
    }

    pub(super) fn text(&self) -> String {
        match &self.body {
            Body::Source(content) => content.text(),
            Body::Inline(inline) => inline.source().to_owned(),
        }
    }

    pub(super) fn cursor(&self) -> (Position, Option<Position>) {
        match &self.body {
            Body::Source(content) => {
                let cursor = content.cursor();
                (cursor.position, cursor.selection)
            }
            Body::Inline(inline) => {
                let lines = position::lines_of(inline.source());
                let at = |offset| position::position_at(&lines, offset);
                (
                    at(inline.cursor()),
                    inline.anchor().filter(|&a| a != inline.cursor()).map(at),
                )
            }
        }
    }

    pub(super) fn select(&mut self, anchor: Option<usize>, cursor: usize) {
        match &mut self.body {
            Body::Source(content) => {
                let lines = position::lines(content);
                let position = position::position_at(&lines, cursor);
                let selection = anchor
                    .map(|at| position::position_at(&lines, at))
                    .filter(|&at| at != position);
                content.move_to(Cursor {
                    position,
                    selection,
                });
            }
            Body::Inline(inline) => inline.select(anchor, cursor),
        }
    }

    pub(super) fn column(&self) -> usize {
        let text = self.text();
        let lines = position::lines_of(&text);
        let at = position::position_at(&lines, self.offset());
        let line = lines[at.line];
        position::char_column(&text[line.start..line.start + line.text], at.column)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "行號與位元組數只用來估算捲動比例，精度損失無妨"
    )]
    pub(super) fn line_span(&self) -> (f32, f32) {
        match &self.body {
            Body::Source(content) => {
                let lines = content.line_count().max(1) as f32;
                let line = content.cursor().position.line as f32;
                (line / lines, (line + 1.0) / lines)
            }
            Body::Inline(inline) => {
                let len = inline.source().len().max(1) as f32;
                let at = inline.cursor() as f32 / len;
                (at, at)
            }
        }
    }
}

pub(super) fn wants_inline(document: &Document, range: SourceRange) -> bool {
    match session::contained(document, range) {
        [] => true,
        [block] => matches!(
            block.kind(),
            BlockKind::Paragraph | BlockKind::Heading { .. }
        ),
        _ => false,
    }
}
