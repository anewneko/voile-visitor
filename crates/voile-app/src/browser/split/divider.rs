use iced::advanced::mouse::{Click, click};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::{
    Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, mouse, window,
};

use super::Half;
use crate::theme;

pub(super) const MIN_WIDTH: f32 = 320.0;
pub(super) const DIVIDER: f32 = 7.0;
pub(super) const EVEN: f32 = 0.5;
const LINE: f32 = 1.0;
const MOVING_LINE: f32 = 2.0;

pub(super) struct SplitView<'a, M> {
    halves: [Element<'a, M>; 2],
    focus: Half,
    ratio: f32,
    on_press: Box<dyn Fn(Half) -> M + 'a>,
    on_resize: Box<dyn Fn(f32) -> M + 'a>,
}

#[derive(Default)]
struct State {
    moving: Option<Moving>,
    click: Option<Click>,
}

#[derive(Clone, Copy)]
struct Moving {
    from: f32,
    to: f32,
}

pub(super) fn split_view<'a, M>(
    halves: [Element<'a, M>; 2],
    focus: Half,
    ratio: f32,
    on_press: impl Fn(Half) -> M + 'a,
    on_resize: impl Fn(f32) -> M + 'a,
) -> SplitView<'a, M> {
    SplitView {
        halves,
        focus,
        ratio,
        on_press: Box::new(on_press),
        on_resize: Box::new(on_resize),
    }
}

fn is_roomy(total: f32) -> bool {
    total - DIVIDER > 2.0 * MIN_WIDTH
}

pub(super) fn left_width(total: f32, ratio: f32) -> f32 {
    let room = (total - DIVIDER).max(0.0);
    if is_roomy(total) {
        (room * ratio).clamp(MIN_WIDTH, room - MIN_WIDTH).round()
    } else {
        (room / 2.0).round()
    }
}

fn dragged_ratio(bounds: Rectangle, x: f32) -> f32 {
    let room = bounds.width - DIVIDER;
    let left = (x - bounds.x - DIVIDER / 2.0).clamp(MIN_WIDTH, room - MIN_WIDTH);
    left / room
}

fn divider(layout: Layout<'_>) -> Rectangle {
    let bounds = layout.bounds();
    let left = layout
        .children()
        .next()
        .map_or(0.0, |half| half.bounds().width);
    Rectangle {
        x: bounds.x + left,
        width: DIVIDER,
        ..bounds
    }
}

fn pressed_half(layout: Layout<'_>, at: Point) -> Option<Half> {
    layout
        .children()
        .zip([Half::Left, Half::Right])
        .find(|(half, _)| half.bounds().contains(at))
        .map(|(_, half)| half)
}

fn line(renderer: &mut Renderer, bounds: Rectangle, center: f32, width: f32, color: Color) {
    use iced::advanced::Renderer as _;

    renderer.fill_quad(
        renderer::Quad {
            bounds: Rectangle {
                x: (center - width / 2.0).round(),
                width,
                ..bounds
            },
            ..renderer::Quad::default()
        },
        color,
    );
}

impl<M> SplitView<'_, M> {
    fn drag(
        &self,
        state: &mut State,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let bounds = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let grabbed = cursor
                    .position_over(divider(layout))
                    .filter(|_| is_roomy(bounds.width));
                let Some(at) = grabbed else {
                    return false;
                };
                let click = Click::new(at, mouse::Button::Left, state.click);
                state.click = Some(click);
                if click.kind() == click::Kind::Double {
                    state.moving = None;
                    shell.publish((self.on_resize)(EVEN));
                } else {
                    state.moving = Some(Moving {
                        from: at.x,
                        to: at.x,
                    });
                }
                true
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let (Some(moving), Some(at)) = (&mut state.moving, cursor.land().position()) else {
                    return false;
                };
                moving.to = at.x;
                shell.request_redraw();
                true
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let Some(moving) = state.moving.take() else {
                    return false;
                };
                if (moving.to - moving.from).abs() >= 1.0 && is_roomy(bounds.width) {
                    shell.publish((self.on_resize)(dragged_ratio(bounds, moving.to)));
                }
                shell.request_redraw();
                true
            }
            Event::Window(window::Event::Unfocused) => {
                state.moving = None;
                false
            }
            _ => false,
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for SplitView<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.halves.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.halves);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.max();
        let left = left_width(size.width, self.ratio);
        let right = (size.width - DIVIDER - left).max(0.0);
        let places = [(0.0, left), (left + DIVIDER, right)];
        let children = self
            .halves
            .iter_mut()
            .zip(&mut tree.children)
            .zip(places)
            .map(|((half, tree), (x, width))| {
                let limits = layout::Limits::new(Size::ZERO, Size::new(width, size.height));
                half.as_widget_mut()
                    .layout(tree, renderer, &limits)
                    .move_to(Point::new(x, 0.0))
            })
            .collect();
        layout::Node::with_children(size, children)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((half, tree), layout) in self
                .halves
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                half.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if self.drag(state, event, layout, cursor, shell) {
            shell.capture_event();
            return;
        }
        if let Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Middle | mouse::Button::Right,
        )) = event
            && let Some(half) = cursor
                .position()
                .and_then(|at| pressed_half(layout, at))
                .filter(|half| *half != self.focus)
        {
            shell.publish((self.on_press)(half));
        }
        for ((half, tree), layout) in self
            .halves
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            half.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        let over = is_roomy(layout.bounds().width) && cursor.is_over(divider(layout));
        if state.moving.is_some() || over {
            return mouse::Interaction::ResizingHorizontally;
        }
        self.halves
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((half, tree), layout)| {
                half.as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        for ((half, tree), layout) in self
            .halves
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            half.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
        let scheme = theme::scheme(theme);
        let place = divider(layout);
        line(renderer, place, place.center_x(), LINE, scheme.border);
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        if let Some(moving) = state.moving.filter(|_| is_roomy(bounds.width)) {
            let left = dragged_ratio(bounds, moving.to) * (bounds.width - DIVIDER);
            let center = bounds.x + left + DIVIDER / 2.0;
            renderer.with_layer(bounds, |renderer| {
                line(renderer, bounds, center, MOVING_LINE, scheme.focus);
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(
            &mut self.halves,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, M: 'a> From<SplitView<'a, M>> for Element<'a, M> {
    fn from(widget: SplitView<'a, M>) -> Self {
        Element::new(widget)
    }
}
