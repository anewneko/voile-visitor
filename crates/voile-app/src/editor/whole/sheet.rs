use iced::advanced::graphics::text::cosmic_text::Buffer;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, renderer};
use iced::widget::Id;
use iced::widget::text_editor::{Position, TextEditor};
use iced::{Element, Event, Length, Rectangle, Size, Theme};
use voile_core::document::Document;

use super::face::WideRuns;
use super::probe::Probe;
use crate::editor::{Message, PADDING_Y};
use crate::render::{Asked, Page};

pub(super) struct Sheet<'a> {
    pub(super) editor: TextEditor<'a, WideRuns, Message, Theme, Probe>,
    pub(super) document: &'a Document,
    pub(super) page: &'a Page,
    pub(super) start: usize,
    pub(super) cursor: Position,
    pub(super) caret: &'a Id,
}

type Inner<'a> = dyn Widget<Message, Theme, Probe> + 'a;

impl<'a> Sheet<'a> {
    fn inner(&self) -> &Inner<'a> {
        &self.editor
    }

    fn inner_mut(&mut self) -> &mut Inner<'a> {
        &mut self.editor
    }

    fn drawn(&self, tree: &Tree, layout: Layout<'_>) -> Probe {
        let mut probe = Probe::default();
        self.inner().draw(
            tree,
            &mut probe,
            self.page.theme(),
            &renderer::Style::default(),
            layout,
            mouse::Cursor::Unavailable,
            &layout.bounds(),
        );
        probe
    }

    fn report(&self, buffer: &Buffer, bounds: Rectangle, operation: &mut dyn Operation) {
        let height = buffer.metrics().line_height;
        let text = Rectangle {
            y: bounds.y + PADDING_Y,
            ..bounds
        };
        let at = |top: usize, bottom: usize| Rectangle {
            y: text.y + rows(top) * height,
            height: rows(bottom - top) * height,
            ..text
        };
        let mut blocks = self
            .document
            .blocks()
            .iter()
            .zip(self.page.block_ids())
            .peekable();
        let (mut offset, mut row, mut top) = (self.start, 0, None);
        let mut first = true;
        for (index, line) in buffer.lines.iter().enumerate() {
            let count = line.layout_opt().map_or(1, Vec::len);
            let next = offset + line.text().len() + line.ending().as_str().len();
            let last = index + 1 == buffer.lines.len();
            while let Some((block, id)) = blocks.peek() {
                let range = block.range();
                if range.start >= next && !last {
                    break;
                }
                let from = *top.get_or_insert(if first { 0 } else { row });
                if range.end > next && !last {
                    break;
                }
                operation.container(Some(id), at(from, row + count));
                blocks.next();
                (top, first) = (None, false);
            }
            if index == self.cursor.line {
                let inside = line.layout_opt().map_or(0, |layout| {
                    layout
                        .iter()
                        .position(|line| {
                            let end = line.glyphs.last().map_or(0, |glyph| glyph.end);
                            self.cursor.column <= end
                        })
                        .unwrap_or(layout.len().saturating_sub(1))
                });
                let caret = at(row + inside, row + inside + 1);
                operation.container(Some(self.caret), caret);
            }
            offset = next;
            row += count;
        }
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "行數遠小於 f32 能精確表示的整數上限"
)]
fn rows(count: usize) -> f32 {
    count as f32
}

impl Widget<Message, Theme, iced::Renderer> for Sheet<'_> {
    fn tag(&self) -> tree::Tag {
        self.inner().tag()
    }

    fn state(&self) -> tree::State {
        self.inner().state()
    }

    fn size(&self) -> Size<Length> {
        self.inner().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let probe = Probe::default();
        let node = self.inner_mut().layout(tree, &probe, limits);
        let styled = self.drawn(tree, Layout::new(&node)).with_buffer(|buffer| {
            let count = buffer
                .lines
                .iter()
                .map(|line| line.layout_opt().map_or(1, Vec::len))
                .sum();
            rows(count) * buffer.metrics().line_height + 2.0 * PADDING_Y
        });
        match styled {
            Some(height) if (height - node.size().height).abs() > 0.5 => {
                self.inner_mut().layout(tree, &probe, limits)
            }
            _ => node,
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let probe = Probe::default();
        self.inner_mut().update(
            tree, event, layout, cursor, &probe, clipboard, shell, viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut probe = Probe::default();
        self.inner()
            .draw(tree, &mut probe, theme, style, layout, cursor, viewport);
        probe.replay(renderer);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.inner()
            .mouse_interaction(tree, layout, cursor, viewport, &Probe::default())
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner_mut()
            .operate(tree, layout, &Probe::default(), operation);
        let mut asked = Asked(false);
        operation.custom(None, layout.bounds(), &mut asked);
        if asked.0 {
            let probe = self.drawn(tree, layout);
            let _ = probe.with_buffer(|buffer| self.report(buffer, layout.bounds(), operation));
        }
    }
}

impl<'a> From<Sheet<'a>> for Element<'a, Message> {
    fn from(sheet: Sheet<'a>) -> Self {
        Self::new(sheet)
    }
}
