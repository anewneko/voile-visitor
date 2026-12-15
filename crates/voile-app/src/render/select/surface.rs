use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};

use super::probe::{Pieces, Probe};
use super::{Selection, Spot};

const DRAG_DISTANCE: f32 = 4.0;

pub(crate) struct Surface<'a, M> {
    content: Element<'a, M>,
    on_select: Box<dyn Fn(Option<Selection>) -> M + 'a>,
    selecting: bool,
}

#[derive(Debug, Clone, Copy, Default)]
enum Drag {
    #[default]
    Idle,
    Pressed {
        origin: Point,
        anchor: Spot,
    },
    Dragging {
        anchor: Spot,
        focus: Spot,
    },
}

pub(crate) fn surface<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    selecting: bool,
    on_select: impl Fn(Option<Selection>) -> M + 'a,
) -> Surface<'a, M> {
    Surface {
        content: content.into(),
        on_select: Box::new(on_select),
        selecting,
    }
}

impl<M> Surface<'_, M> {
    fn probe(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer) -> Pieces {
        let mut probe = Probe::default();
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, &mut probe);
        probe.into_pieces()
    }

    fn press(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        at: Option<Point>,
    ) -> Option<Drag> {
        let origin = at?;
        let anchor = self.probe(tree, layout, renderer).under(origin)?;
        Some(Drag::Pressed { origin, anchor })
    }

    fn drag(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        drag: Drag,
        at: Point,
    ) -> Drag {
        let (anchor, previous) = match drag {
            Drag::Pressed { origin, anchor } if origin.distance(at) > DRAG_DISTANCE => {
                (anchor, None)
            }
            Drag::Dragging { anchor, focus } => (anchor, Some(focus)),
            other => return other,
        };
        let focus = self
            .probe(tree, layout, renderer)
            .nearest(at)
            .unwrap_or(anchor);
        if previous != Some(focus) {
            return Drag::Dragging { anchor, focus };
        }
        drag
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "與 Widget::update 的參數相同，只是轉給子元件"
    )]
    fn forward(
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
}

impl<M> Widget<M, Theme, Renderer> for Surface<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Drag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Drag::Idle)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let drag = *tree.state.downcast_ref::<Drag>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pressed) = self.press(tree, layout, renderer, cursor.position()) {
                    *tree.state.downcast_mut::<Drag>() = pressed;
                    shell.capture_event();
                    return;
                }
                if self.selecting {
                    shell.publish((self.on_select)(None));
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(at) = cursor.land().position() {
                    let next = self.drag(tree, layout, renderer, drag, at);
                    if let Drag::Dragging { anchor, focus } = next
                        && !matches!(drag, Drag::Dragging { focus: last, .. } if last == focus)
                    {
                        shell.publish((self.on_select)(Some(Selection { anchor, focus })));
                    }
                    *tree.state.downcast_mut::<Drag>() = next;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *tree.state.downcast_mut::<Drag>() = Drag::Idle;
                match drag {
                    Drag::Pressed { origin, .. } => {
                        if self.selecting {
                            shell.publish((self.on_select)(None));
                        }
                        let at = mouse::Cursor::Available(origin);
                        for replay in [
                            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                            event.clone(),
                        ] {
                            self.forward(
                                tree, &replay, layout, at, renderer, clipboard, shell, viewport,
                            );
                        }
                        shell.capture_event();
                        return;
                    }
                    Drag::Dragging { .. } => {
                        shell.capture_event();
                        return;
                    }
                    Drag::Idle => {}
                }
            }
            _ => {}
        }
        self.forward(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if matches!(tree.state.downcast_ref::<Drag>(), Drag::Dragging { .. }) {
            return mouse::Interaction::Text;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, M: 'a> From<Surface<'a, M>> for Element<'a, M> {
    fn from(widget: Surface<'a, M>) -> Self {
        Element::new(widget)
    }
}
