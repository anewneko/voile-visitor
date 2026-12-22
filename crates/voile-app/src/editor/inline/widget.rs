use iced::advanced::graphics::text::Paragraph;
use iced::advanced::input_method::{InputMethod, Purpose};
use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::{Paragraph as _, Span};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::text::{self as text_widget, LineHeight, Shaping, Wrapping};
use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, input_method, layout, renderer};
use iced::{
    Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, alignment,
    mouse, window,
};

use super::display::Bias;
use super::geometry;
use super::keys::{self, Key};
use super::spans::{self, Colors};
use super::state::{Action, Inline};
use crate::editor::EDITOR_ID;
use crate::render::DEFAULT_FONT;

type OnAction<'a, M> = Box<dyn Fn(Action) -> M + 'a>;

pub(crate) struct InlineEditor<'a, M> {
    inline: &'a Inline,
    on_action: OnAction<'a, M>,
    colors: Colors,
    size: f32,
    line_height: f32,
}

#[derive(Default)]
struct State {
    paragraph: Paragraph,
    spans: Vec<Span<'static>>,
    focused: bool,
    dragging: bool,
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
        self.dragging = false;
    }
}

pub(crate) fn inline_editor<'a, M>(
    inline: &'a Inline,
    on_action: impl Fn(Action) -> M + 'a,
) -> InlineEditor<'a, M> {
    InlineEditor {
        inline,
        on_action: Box::new(on_action),
        colors: Colors::of(&crate::theme::theme(false)),
        size: 16.0,
        line_height: 1.6,
    }
}

impl<M> InlineEditor<'_, M> {
    pub(crate) fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn colors(mut self, colors: Colors) -> Self {
        self.colors = colors;
        self
    }

    fn prepare(&self, state: &mut State, bounds: Size) {
        let spans = spans::spans(&self.inline.display(), &self.colors);
        if spans == state.spans && state.paragraph.bounds() == bounds {
            return;
        }
        state.paragraph = Paragraph::with_spans(iced::advanced::Text {
            content: spans.as_slice(),
            bounds,
            size: Pixels(self.size),
            line_height: LineHeight::Relative(self.line_height),
            font: DEFAULT_FONT,
            align_x: text_widget::Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        });
        state.spans = spans;
    }

    fn caret(&self, state: &State) -> Rectangle {
        geometry::caret(state.paragraph.buffer(), self.inline.caret())
    }

    fn keyed(&self, state: &State, key: Key, clipboard: &mut dyn Clipboard) -> Option<Action> {
        let buffer = state.paragraph.buffer();
        let at = self.inline.caret();
        let place = |display: usize, bias: Bias, select: bool| Action::Place {
            display,
            bias,
            select,
        };
        Some(match key {
            Key::Action(action) => action,
            Key::Vertical { down, select } => {
                let caret = self.caret(state);
                let y = if down {
                    caret.y + caret.height * 1.5
                } else {
                    caret.y - caret.height * 0.5
                };
                let size = state.paragraph.min_bounds();
                let target = (y >= 0.0 && y <= size.height)
                    .then(|| geometry::hit(buffer, size, Point::new(caret.x, y)));
                Action::Vertical {
                    down,
                    select,
                    target,
                }
            }
            Key::Home { select } => place(geometry::line_edges(buffer, at).0, Bias::Before, select),
            Key::End { select } => place(geometry::line_edges(buffer, at).1, Bias::After, select),
            Key::Copy { cut } => {
                let text = self.inline.selected_source()?.to_owned();
                clipboard.write(iced::advanced::clipboard::Kind::Standard, text);
                if !cut {
                    return None;
                }
                Action::Backspace
            }
            Key::Paste => Action::Paste(clipboard.read(iced::advanced::clipboard::Kind::Standard)?),
        })
    }
}

impl<M> Widget<M, Theme, Renderer> for InlineEditor<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(Some(&Id::new(EDITOR_ID)), layout.bounds(), state);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        layout::sized(limits, Length::Fill, Length::Shrink, |limits| {
            self.prepare(state, Size::new(limits.max().width, f32::INFINITY));
            let height = state
                .paragraph
                .min_bounds()
                .height
                .max(self.size * self.line_height);
            Size::new(limits.max().width, height)
        })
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
        let state = tree.state.downcast_ref::<State>();
        let colors = self.colors;
        let translation = layout.position() - Point::ORIGIN;
        if let Some((from, to)) = self.inline.selected_display() {
            for bounds in geometry::highlights(state.paragraph.buffer(), from, to) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: bounds + translation,
                        ..renderer::Quad::default()
                    },
                    colors.selection,
                );
            }
        }
        for (index, span) in state.spans.iter().enumerate() {
            let background = span.highlight.map(|highlight| highlight.background);
            if !span.underline && background.is_none() {
                continue;
            }
            for bounds in state.paragraph.span_bounds(index) {
                if let Some(background) = background {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: bounds + translation,
                            ..renderer::Quad::default()
                        },
                        background,
                    );
                }
                if span.underline {
                    let line = Rectangle::new(
                        Point::new(bounds.x, bounds.y + bounds.height - 3.0),
                        Size::new(bounds.width, 1.0),
                    );
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: line + translation,
                            ..renderer::Quad::default()
                        },
                        span.color.unwrap_or(colors.text),
                    );
                }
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
        if state.focused {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: self.caret(state) + translation,
                    ..renderer::Quad::default()
                },
                colors.caret,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let point = |cursor: mouse::Cursor| cursor.position_in(bounds);
        let action = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.focused = point(cursor).is_some();
                state.dragging = state.focused;
                point(cursor).map(|at| {
                    let (display, bias) =
                        geometry::hit(state.paragraph.buffer(), bounds.size(), at);
                    Action::Place {
                        display,
                        bias,
                        select: false,
                    }
                })
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                cursor.position().map(|at| {
                    let at = at - Vector::new(bounds.x, bounds.y);
                    let (display, bias) =
                        geometry::hit(state.paragraph.buffer(), bounds.size(), at);
                    Action::Place {
                        display,
                        bias,
                        select: true,
                    }
                })
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                None
            }
            Event::Keyboard(event) if state.focused => {
                keys::key(event).and_then(|key| self.keyed(state, key, clipboard))
            }
            Event::InputMethod(event) if state.focused => match event {
                input_method::Event::Preedit(text, caret) => {
                    Some(Action::Preedit(text.clone(), caret.clone()))
                }
                input_method::Event::Commit(text) => Some(Action::Commit(text.clone())),
                input_method::Event::Closed => Some(Action::Preedit(String::new(), None)),
                input_method::Event::Opened => None,
            },
            Event::Window(window::Event::RedrawRequested(_)) if state.focused => {
                let caret = self.caret(state) + (layout.position() - Point::ORIGIN);
                shell.request_input_method(&InputMethod::<&str>::Enabled {
                    cursor: caret,
                    purpose: Purpose::Normal,
                    preedit: None,
                });
                None
            }
            _ => None,
        };
        if let Some(action) = action {
            shell.publish((self.on_action)(action));
            shell.capture_event();
        } else if matches!(event, Event::Keyboard(_)) && state.focused {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, M: 'a> From<InlineEditor<'a, M>> for Element<'a, M> {
    fn from(widget: InlineEditor<'a, M>) -> Self {
        Element::new(widget)
    }
}
