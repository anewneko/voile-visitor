use iced::advanced::graphics::text::Paragraph;
use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::{Difference, Paragraph as _, Renderer as _, Span};
use iced::advanced::widget::text::{self as text_widget, LineHeight, Shaping, Wrapping};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer};
use iced::{
    Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
    alignment, mouse,
};

use super::PieceKey;
use super::figure::{Figure, FigureState, FigureStyle};
use super::geometry::{self, Extent};

type OnLink<'a, M> = Box<dyn Fn(usize) -> M + 'a>;

pub(crate) struct Piece<'a, M> {
    pub(super) spans: Vec<Span<'a, usize>>,
    key: PieceKey,
    pub(super) size: f32,
    pub(super) line_height: f32,
    width: Length,
    pub(super) selected: Option<(usize, usize)>,
    pub(super) selection_color: Color,
    pub(super) figures: Vec<Figure>,
    pub(super) figure_style: FigureStyle,
    hovered_link: Option<usize>,
    on_link_click: Option<OnLink<'a, M>>,
}

pub(super) struct PieceState {
    pub key: PieceKey,
    pub paragraph: Paragraph,
    spans: Vec<Span<'static, usize>>,
    span_pressed: Option<usize>,
    extent: Option<Extent>,
    pub(super) figures: Vec<FigureState>,
}

impl PieceState {
    pub(super) fn links(&self) -> Vec<bool> {
        self.spans.iter().map(|span| span.link.is_some()).collect()
    }
}

pub(crate) fn piece<M>(spans: Vec<Span<'_, usize>>, key: PieceKey) -> Piece<'_, M> {
    Piece {
        spans,
        key,
        size: 16.0,
        line_height: 1.3,
        width: Length::Shrink,
        selected: None,
        selection_color: Color::TRANSPARENT,
        figures: Vec::new(),
        figure_style: FigureStyle {
            scale: 1.0,
            action: Color::BLACK,
            text: Color::BLACK,
            frame: Color::BLACK,
            background: Color::TRANSPARENT,
        },
        hovered_link: None,
        on_link_click: None,
    }
}

impl<'a, M> Piece<'a, M> {
    pub(crate) fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }

    pub(crate) fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub(crate) fn selected(mut self, range: Option<(usize, usize)>, color: Color) -> Self {
        self.selected = range;
        self.selection_color = color;
        self
    }

    pub(crate) fn figures(mut self, figures: Vec<Figure>, style: FigureStyle) -> Self {
        self.figures = figures;
        self.figure_style = style;
        self
    }

    pub(crate) fn on_link_click(mut self, on_link_click: impl Fn(usize) -> M + 'a) -> Self {
        self.on_link_click = Some(Box::new(on_link_click));
        self
    }

    fn text<T>(&self, content: T, bounds: Size, font: iced::Font) -> iced::advanced::Text<T> {
        iced::advanced::Text {
            content,
            bounds,
            size: Pixels(self.size),
            line_height: LineHeight::Relative(self.line_height),
            font,
            align_x: text_widget::Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        }
    }

    fn prepare(&self, state: &mut PieceState, bounds: Size, font: iced::Font) {
        if state.spans == self.spans {
            match state.paragraph.compare(self.text((), bounds, font)) {
                Difference::None => {}
                Difference::Bounds => state.paragraph.resize(bounds),
                Difference::Shape => self.reshape(state, bounds, font),
            }
        } else {
            self.reshape(state, bounds, font);
            state.spans = self.spans.iter().cloned().map(Span::to_static).collect();
        }
    }

    fn reshape(&self, state: &mut PieceState, bounds: Size, font: iced::Font) {
        state.paragraph = Paragraph::with_spans(self.text(self.spans.as_slice(), bounds, font));
        state.extent = None;
    }

    pub(crate) fn extent(&self, tree: &mut Tree, renderer: &Renderer) -> Extent {
        let state = tree.state.downcast_mut::<PieceState>();
        let bounds = match state.paragraph.bounds() {
            Size::ZERO => Size::INFINITE,
            bounds => bounds,
        };
        self.prepare(state, bounds, renderer.default_font());
        *state
            .extent
            .get_or_insert_with(|| geometry::extent(state.paragraph.buffer()))
    }

    fn draw_decorations(
        &self,
        state: &PieceState,
        renderer: &mut Renderer,
        text_color: Color,
        layout: Layout<'_>,
    ) {
        let translation = layout.position() - Point::ORIGIN;
        for (index, span) in self.spans.iter().enumerate() {
            let hovered = self.on_link_click.is_some() && Some(index) == self.hovered_link;
            if span.highlight.is_none() && !span.underline && !span.strikethrough && !hovered {
                continue;
            }
            let regions = state.paragraph.span_bounds(index);
            if let Some(highlight) = span.highlight {
                for bounds in &regions {
                    let bounds = Rectangle::new(
                        bounds.position() - Vector::new(span.padding.left, span.padding.top),
                        bounds.size() + Size::new(span.padding.x(), span.padding.y()),
                    );
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: bounds + translation,
                            border: highlight.border,
                            ..renderer::Quad::default()
                        },
                        highlight.background,
                    );
                }
            }
            if span.underline || span.strikethrough || hovered {
                let size = span.size.unwrap_or(Pixels(self.size));
                let line_height = span
                    .line_height
                    .unwrap_or(LineHeight::Relative(self.line_height))
                    .to_absolute(size);
                let color = span.color.unwrap_or(text_color);
                let baseline =
                    translation + Vector::new(0.0, size.0 + (line_height.0 - size.0) / 2.0);
                for bounds in &regions {
                    let mut lines = Vec::new();
                    if span.underline || hovered {
                        lines.push(size.0 * 0.08);
                    }
                    if span.strikethrough {
                        lines.push(size.0 / 2.0);
                    }
                    for lift in lines {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    bounds.position() + baseline - Vector::new(0.0, lift),
                                    Size::new(bounds.width, 1.0),
                                ),
                                ..renderer::Quad::default()
                            },
                            color,
                        );
                    }
                }
            }
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Piece<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PieceState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PieceState {
            key: self.key,
            paragraph: Paragraph::default(),
            spans: Vec::new(),
            span_pressed: None,
            extent: None,
            figures: Vec::new(),
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<PieceState>();
        state.key = self.key;
        let font = renderer.default_font();
        self.arrange(state, limits.max().width, font);
        layout::sized(limits, self.width, Length::Shrink, |limits| {
            self.prepare(state, limits.max(), font);
            if self.recalibrate(state) {
                self.arrange(state, limits.max().width, font);
                self.prepare(state, limits.max(), font);
            }
            state.paragraph.min_bounds()
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<PieceState>();
        state.key = self.key;
        operation.custom(None, layout.bounds(), state);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if !layout.bounds().intersects(viewport) {
            return;
        }
        let state = tree.state.downcast_ref::<PieceState>();
        self.draw_decorations(state, renderer, defaults.text_color, layout);
        if let Some((from, to)) = self.selected {
            let translation = layout.position() - Point::ORIGIN;
            let width = layout.bounds().width;
            for bounds in geometry::highlights(state.paragraph.buffer(), from, to, width) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: bounds + translation,
                        ..renderer::Quad::default()
                    },
                    self.selection_color,
                );
            }
        }
        text_widget::draw(
            renderer,
            defaults,
            layout.bounds(),
            &state.paragraph,
            text_widget::Style::default(),
            viewport,
        );
        self.draw_figures(state, renderer, layout);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let Some(on_link_click) = &self.on_link_click else {
            return;
        };
        let state = tree.state.downcast_mut::<PieceState>();
        let was_hovered = self.hovered_link.is_some();
        self.hovered_link = cursor
            .position_in(layout.bounds())
            .and_then(|position| state.paragraph.hit_span(position))
            .filter(|&span| self.spans.get(span).is_some_and(|span| span.link.is_some()));
        if was_hovered != self.hovered_link.is_some() {
            shell.request_redraw();
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if self.hovered_link.is_some() {
                    state.span_pressed = self.hovered_link;
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(span) = state.span_pressed.take()
                    && Some(span) == self.hovered_link
                    && let Some(link) = self.spans.get(span).and_then(|span| span.link)
                {
                    shell.publish(on_link_click(link));
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.hovered_link.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, M: 'a> From<Piece<'a, M>> for Element<'a, M> {
    fn from(widget: Piece<'a, M>) -> Self {
        Element::new(widget)
    }
}
