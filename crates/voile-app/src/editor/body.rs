use iced::Point;
use iced::advanced::text::Renderer;
use iced::widget::text_editor::{Action, Content, Cursor, Motion, Position};
use voile_core::document::{BlockKind, Document, SourceRange};

use super::inline::Inline;
use super::position::{self, LineSpan};
use super::session;
use super::whole::Whole;
use crate::render::Context;

pub(super) enum Body {
    Source(Content),
    Inline(Box<Inline>),
    Whole(Whole),
}

pub(super) struct Session {
    pub range: SourceRange,
    pub body: Body,
    pub pending: Option<Point>,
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
        }
    }

    pub(super) fn is_source(&self) -> bool {
        !matches!(self.body, Body::Inline(_))
    }

    pub(super) fn offset(&self) -> usize {
        match &self.body {
            Body::Source(content) => {
                position::offset_of(&position::lines(content), content.cursor().position)
            }
            Body::Inline(inline) => inline.cursor(),
            Body::Whole(whole) => {
                let content = &whole.content;
                position::offset_of(&position::lines(content), content.cursor().position)
            }
        }
    }

    pub(super) fn lines(&self) -> Vec<LineSpan> {
        match &self.body {
            Body::Source(content) => position::lines(content),
            Body::Inline(inline) => position::lines_of(inline.source()),
            Body::Whole(whole) => position::lines(&whole.content),
        }
    }

    pub(super) fn text(&self) -> String {
        match &self.body {
            Body::Source(content) => content.text(),
            Body::Inline(inline) => inline.source().to_owned(),
            Body::Whole(whole) => whole.content.text(),
        }
    }

    pub(super) fn cursor(&self) -> (Position, Option<Position>) {
        match &self.body {
            Body::Source(content) => {
                let cursor = content.cursor();
                (cursor.position, cursor.selection)
            }
            Body::Whole(whole) => {
                let cursor = whole.content.cursor();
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

    pub(super) fn has_selection(&self) -> bool {
        let (position, selection) = self.cursor();
        selection.is_some_and(|other| other != position)
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        let text = match &self.body {
            Body::Source(content) => content.selection(),
            Body::Inline(inline) => inline.selected_source().map(str::to_owned),
            Body::Whole(whole) => whole.content.selection(),
        };
        text.filter(|text| !text.is_empty())
    }

    pub(super) fn select(&mut self, anchor: Option<usize>, cursor: usize) {
        match &mut self.body {
            Body::Source(content) => select(content, anchor, cursor),
            Body::Inline(inline) => inline.select(anchor, cursor),
            Body::Whole(whole) => select(&mut whole.content, anchor, cursor),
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
            Body::Whole(_) => (0.0, 1.0),
        }
    }
}

pub(super) fn select<R: Renderer>(content: &mut Content<R>, anchor: Option<usize>, cursor: usize) {
    let lines = position::lines(content);
    let position = position::position_at(&lines, cursor);
    let selection = anchor
        .map(|at| position::position_at(&lines, at))
        .filter(|&at| at != position);
    match selection {
        None => select_at(content, position),
        selection => content.move_to(Cursor {
            position,
            selection,
        }),
    }
}

pub(super) fn select_at<R: Renderer>(content: &mut Content<R>, position: Position) {
    if content.cursor().selection.is_some() {
        content.perform(Action::Move(Motion::Left));
    }
    content.move_to(Cursor {
        position,
        selection: None,
    });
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
