use std::sync::atomic::{AtomicU32, Ordering};

use iced::advanced::Layout;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::graphics::text::cosmic_text::Buffer;
use iced::advanced::image::{FilterMethod, Image, Renderer as _};
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::text::{Paragraph as _, Renderer as _, Span};
use iced::advanced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::{
    Background, Border, Color, Font, Pixels, Point, Radians, Rectangle, Renderer, Size, Vector,
    alignment,
};

use super::piece::{Piece, PieceState};
use crate::render::font::Face;
use crate::render::picture::{PLACEHOLDER_GLYPHS, Shown, fit};
use crate::render::view::style::MAX_WIDTH;

const LABEL_SIZE: f32 = 13.0;
const LABEL_LINE_HEIGHT: f32 = 1.4;
const LABEL_PADDING: f32 = 6.0;
const FRAME_RADIUS: f32 = 4.0;
const LABEL_GUESS: f32 = 240.0;
const SELECTED_ALPHA: f32 = 0.45;
const DEFAULT_ADVANCE: f32 = 0.6;
const CALIBRATION_SLACK: f32 = 0.5;

#[derive(Debug, Clone)]
pub(crate) struct Figure {
    pub span: usize,
    pub shown: Shown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FigureStyle {
    pub scale: f32,
    pub action: Color,
    pub text: Color,
    pub frame: Color,
    pub background: Color,
}

#[derive(Default)]
pub(super) struct FigureState {
    size: Size,
    label: Option<(String, f32, Paragraph)>,
}

pub(crate) fn initial_span<'a>(
    span: Span<'a, usize>,
    shown: &Shown,
    line: f32,
    scale: f32,
) -> Span<'a, usize> {
    let size = match shown {
        Shown::Image(_, size) | Shown::Frame(size) => fit(*size * scale, MAX_WIDTH * scale),
        Shown::Label(text) | Shown::Blocked(text) => {
            let glyphs = f32::from(u16::try_from(text.chars().count()).unwrap_or(u16::MAX));
            let guess = (glyphs * LABEL_SIZE + LABEL_PADDING * 2.0) * scale;
            Size::new(
                guess.min(LABEL_GUESS * scale),
                (LABEL_SIZE * LABEL_LINE_HEIGHT + LABEL_PADDING * 2.0) * scale,
            )
        }
    };
    sized(span, size, line)
}

fn sized(span: Span<'_, usize>, size: Size, line: f32) -> Span<'_, usize> {
    let font_size = size.width / (f32::from(PLACEHOLDER_GLYPHS) * advance());
    span.size(Pixels(font_size))
        .line_height(LineHeight::Absolute(Pixels(size.height.max(line))))
        .color(Color::TRANSPARENT)
        .font(Face::Mono.font())
}

static ADVANCE: AtomicU32 = AtomicU32::new(0);

fn advance() -> f32 {
    match f32::from_bits(ADVANCE.load(Ordering::Relaxed)) {
        known if known > 0.0 => known,
        _ => DEFAULT_ADVANCE,
    }
}

fn calibrate(measured: f32, target: f32) -> bool {
    if measured <= 0.0 || target <= 0.0 || (measured - target).abs() <= CALIBRATION_SLACK {
        return false;
    }
    let corrected = advance() * measured / target;
    ADVANCE.store(corrected.to_bits(), Ordering::Relaxed);
    true
}

struct Placement {
    x: f32,
    top: f32,
    line: f32,
    width: f32,
}

fn placement(buffer: &Buffer, span: usize) -> Option<Placement> {
    let mut found: Option<Placement> = None;
    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter().filter(|glyph| glyph.metadata == span) {
            match &mut found {
                Some(place) => place.width += glyph.w,
                None => {
                    found = Some(Placement {
                        x: glyph.x,
                        top: run.line_top,
                        line: run.line_height,
                        width: glyph.w,
                    });
                }
            }
        }
    }
    found
}

fn label_text(content: &str, bounds: Size, font: Font, size: f32) -> iced::advanced::Text<&str> {
    iced::advanced::Text {
        content,
        bounds,
        size: Pixels(size),
        line_height: LineHeight::Relative(LABEL_LINE_HEIGHT),
        font,
        align_x: iced::advanced::text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::WordOrGlyph,
    }
}

impl<M> Piece<'_, M> {
    pub(super) fn arrange(&mut self, state: &mut PieceState, room: f32, font: Font) {
        if self.figures.is_empty() {
            return;
        }
        state
            .figures
            .resize_with(self.figures.len(), FigureState::default);
        let scale = self.figure_style.scale;
        let room = if room.is_finite() {
            room - 1.0
        } else {
            MAX_WIDTH * scale
        };
        let line = self.size * self.line_height;
        for (figure, figure_state) in self.figures.iter().zip(&mut state.figures) {
            let size = match &figure.shown {
                Shown::Image(_, size) | Shown::Frame(size) => fit(*size * scale, room),
                Shown::Label(text) | Shown::Blocked(text) => {
                    figure_state.label_size(text, room, font, scale)
                }
            };
            figure_state.size = size;
            if let Some(span) = self.spans.get_mut(figure.span) {
                *span = sized(span.clone(), size, line);
            }
        }
    }

    pub(super) fn draw_figures(
        &self,
        state: &PieceState,
        renderer: &mut Renderer,
        layout: Layout<'_>,
    ) {
        let origin = layout.position() - Point::ORIGIN;
        let mut offset = 0;
        let mut starts = Vec::with_capacity(self.spans.len());
        for span in &self.spans {
            starts.push(offset);
            offset += span.text.len();
        }
        for (figure, figure_state) in self.figures.iter().zip(&state.figures) {
            let Some(place) = placement(state.paragraph.buffer(), figure.span) else {
                continue;
            };
            let size = figure_state.size;
            let bounds = Rectangle::new(
                Point::new(
                    place.x,
                    place.top + (place.line - size.height).max(0.0) / 2.0,
                ) + origin,
                size,
            );
            match &figure.shown {
                Shown::Image(handle, _) => renderer.draw_image(
                    Image {
                        handle: handle.clone(),
                        filter_method: FilterMethod::Linear,
                        rotation: Radians(0.0),
                        border_radius: iced::border::Radius::default(),
                        opacity: 1.0,
                        snap: true,
                    },
                    bounds,
                    bounds,
                ),
                Shown::Frame(_) => self.draw_frame(renderer, bounds),
                Shown::Label(_) => self.draw_label(renderer, figure_state, bounds, false),
                Shown::Blocked(_) => self.draw_label(renderer, figure_state, bounds, true),
            }
            let start = starts.get(figure.span).copied().unwrap_or_default();
            let end = start
                + self
                    .spans
                    .get(figure.span)
                    .map_or(0, |span| span.text.len());
            if self
                .selected
                .is_some_and(|(from, to)| from < end && start < to)
            {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        ..renderer::Quad::default()
                    },
                    Color {
                        a: SELECTED_ALPHA,
                        ..self.selection_color
                    },
                );
            }
        }
    }

    pub(super) fn recalibrate(&self, state: &PieceState) -> bool {
        self.figures
            .iter()
            .zip(&state.figures)
            .find_map(|(figure, figure_state)| {
                let place = placement(state.paragraph.buffer(), figure.span)?;
                Some((place.width, figure_state.size.width))
            })
            .is_some_and(|(measured, target)| calibrate(measured, target))
    }

    fn draw_frame(&self, renderer: &mut Renderer, bounds: Rectangle) {
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    color: self.figure_style.frame,
                    width: 1.0,
                    radius: (FRAME_RADIUS * self.figure_style.scale).into(),
                },
                ..renderer::Quad::default()
            },
            Background::Color(self.figure_style.background),
        );
    }

    fn draw_label(
        &self,
        renderer: &mut Renderer,
        figure_state: &FigureState,
        bounds: Rectangle,
        action: bool,
    ) {
        self.draw_frame(renderer, bounds);
        let Some((_, _, paragraph)) = &figure_state.label else {
            return;
        };
        let padding = LABEL_PADDING * self.figure_style.scale;
        let color = if action {
            self.figure_style.action
        } else {
            self.figure_style.text
        };
        renderer.fill_paragraph(
            paragraph,
            bounds.position() + Vector::new(padding, padding),
            color,
            bounds,
        );
    }
}

impl FigureState {
    fn label_size(&mut self, text: &str, room: f32, font: Font, scale: f32) -> Size {
        let padding = LABEL_PADDING * scale;
        let size = LABEL_SIZE * scale;
        let inner = (room - padding * 2.0).max(1.0);
        let bounds = Size::new(inner, f32::INFINITY);
        match &mut self.label {
            Some((current, current_size, paragraph))
                if current == text && (*current_size - size).abs() < f32::EPSILON =>
            {
                if paragraph.bounds() != bounds {
                    paragraph.resize(bounds);
                }
            }
            _ => {
                let paragraph = Paragraph::with_text(label_text(text, bounds, font, size));
                self.label = Some((text.to_owned(), size, paragraph));
            }
        }
        let measured = self
            .label
            .as_ref()
            .map_or(Size::ZERO, |(_, _, paragraph)| paragraph.min_bounds());
        Size::new(
            (measured.width + padding * 2.0).min(room.max(1.0)),
            measured.height + padding * 2.0,
        )
    }
}
