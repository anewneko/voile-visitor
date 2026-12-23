mod input;

use std::time::{Duration, Instant};

use crate::editor::inline::display::Bias;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::{Difference, Paragraph as _, Renderer as _, Span};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::text::{self as text_widget, LineHeight, Shaping, Wrapping};
use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer};
use iced::keyboard::Modifiers;
use iced::{
    Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, alignment, mouse,
};

use super::caret;
use super::runs::{self, Look};
use super::state::{Action, Inline};
use crate::editor::EDITOR_ID;
use crate::render::{Decor, decorate, highlights};

const BLINK: Duration = Duration::from_millis(500);

type OnAction<'a, M> = Box<dyn Fn(Action) -> M + 'a>;

pub(crate) struct InlineEditor<'a, M> {
    inline: &'a Inline,
    look: Look,
    pending: Option<Point>,
    id: &'static str,
    on_action: OnAction<'a, M>,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    at: Point,
    tick: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
struct Click {
    at: Instant,
    point: Point,
    count: u8,
    bias: Bias,
}

#[derive(Default)]
struct State {
    paragraph: Paragraph,
    spans: Vec<Span<'static, usize>>,
    focused: bool,
    modifiers: Modifiers,
    drag: Option<Drag>,
    click: Option<Click>,
    placed: Option<Point>,
    activity: Option<Instant>,
    now: Option<Instant>,
    viewport: Rectangle,
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
        self.activity = Some(Instant::now());
    }

    fn unfocus(&mut self) {
        self.focused = false;
        self.drag = None;
    }
}

impl State {
    fn caret_visible(&self) -> bool {
        match (self.activity, self.now) {
            (Some(activity), Some(now)) => {
                let elapsed = now.saturating_duration_since(activity);
                (elapsed.as_millis() / BLINK.as_millis()).is_multiple_of(2)
            }
            _ => true,
        }
    }

    fn next_blink(&self, now: Instant) -> Instant {
        let activity = self.activity.unwrap_or(now);
        let elapsed = now.saturating_duration_since(activity).as_millis();
        let steps = u32::try_from(elapsed / BLINK.as_millis() + 1).unwrap_or(u32::MAX);
        activity + BLINK * steps
    }
}

pub(crate) fn inline_editor<'a, M>(
    inline: &'a Inline,
    look: Look,
    pending: Option<Point>,
    on_action: impl Fn(Action) -> M + 'a,
) -> InlineEditor<'a, M> {
    InlineEditor {
        inline,
        look,
        pending,
        id: EDITOR_ID,
        on_action: Box::new(on_action),
    }
}

impl<M> InlineEditor<'_, M> {
    pub(crate) fn id(mut self, id: &'static str) -> Self {
        self.id = id;
        self
    }

    fn text<T>(&self, content: T, bounds: Size, font: iced::Font) -> iced::advanced::Text<T> {
        iced::advanced::Text {
            content,
            bounds,
            size: Pixels(self.look.size()),
            line_height: LineHeight::Relative(self.look.line_height()),
            font,
            align_x: text_widget::Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        }
    }

    fn prepare(&self, state: &mut State, bounds: Size, font: iced::Font) {
        let pieces = runs::pieces(&self.inline.display(), self.look.heading.is_some());
        let spans = runs::spans(&pieces, &self.look);
        if spans == state.spans {
            match state.paragraph.compare(self.text((), bounds, font)) {
                Difference::None => {}
                Difference::Bounds => state.paragraph.resize(bounds),
                Difference::Shape => {
                    state.paragraph = Paragraph::with_spans(self.text(&spans[..], bounds, font));
                }
            }
        } else {
            state.paragraph = Paragraph::with_spans(self.text(&spans[..], bounds, font));
            state.spans = spans;
        }
    }

    fn caret(&self, state: &State) -> Rectangle {
        caret::caret(state.paragraph.buffer(), self.inline.caret())
    }

    fn publish(&self, shell: &mut Shell<'_, M>, action: Action) {
        shell.publish((self.on_action)(action));
    }
}

impl<M> Widget<M, Theme, Renderer> for InlineEditor<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        layout::sized(limits, Length::Fill, Length::Shrink, |limits| {
            let width = limits.max().width;
            self.prepare(
                state,
                Size::new(width, f32::INFINITY),
                renderer.default_font(),
            );
            let line = self.look.size() * self.look.line_height();
            Size::new(width, state.paragraph.min_bounds().height.max(line))
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(Some(&Id::new(self.id)), layout.bounds(), state);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let translation = layout.position() - Point::ORIGIN;
        let decor = Decor {
            spans: &state.spans,
            size: self.look.size(),
            line_height: self.look.line_height(),
            text_color: defaults.text_color,
            hovered: None,
        };
        decorate(renderer, &state.paragraph, &decor, translation);
        if let Some((from, to)) = self.inline.selected_display() {
            let width = layout.bounds().width;
            for bounds in highlights(state.paragraph.buffer(), from, to, width) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: bounds + translation,
                        ..renderer::Quad::default()
                    },
                    self.look.colors.selection,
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
        let caret_shown = self.inline.selection().is_none() || self.inline.is_composing();
        if state.focused && self.inline.is_placed() && caret_shown && state.caret_visible() {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: self.caret(state) + translation,
                    ..renderer::Quad::default()
                },
                crate::theme::scheme(theme).focus,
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
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        state.viewport = *viewport;
        self.handle(state, event, layout, cursor, clipboard, shell);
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
