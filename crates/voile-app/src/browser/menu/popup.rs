use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, input_method, layout, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};

use super::keys::{self, Pressed, Step, target};
use super::list::Panel;

const GAP: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Placement {
    BelowEnd,
    At(Point),
}

#[derive(Default)]
pub(crate) struct Composition {
    active: bool,
}

impl Composition {
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn track(&mut self, event: &Event) {
        if let Event::InputMethod(event) = event {
            self.active =
                matches!(event, input_method::Event::Preedit(text, _) if !text.is_empty());
        }
    }
}

pub(crate) struct Popup<'a, M> {
    anchor: Element<'a, M>,
    panel: Option<Panel<'a, M>>,
    placement: Placement,
    on_dismiss: M,
}

pub(crate) fn popup<'a, M: Clone + 'a>(
    anchor: impl Into<Element<'a, M>>,
    panel: Option<Panel<'a, M>>,
    placement: Placement,
    on_dismiss: M,
) -> Popup<'a, M> {
    Popup {
        anchor: anchor.into(),
        panel,
        placement,
        on_dismiss,
    }
}

impl<'a, M> Popup<'a, M> {
    fn parts(&self) -> impl Iterator<Item = &Element<'a, M>> {
        std::iter::once(&self.anchor).chain(self.panel.as_ref().map(|panel| &panel.element))
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Popup<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Composition>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Composition::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.parts().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let widgets: Vec<&dyn Widget<M, Theme, Renderer>> =
            self.parts().map(Element::as_widget).collect();
        tree.diff_children(&widgets);
    }

    fn size(&self) -> Size<Length> {
        self.anchor.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.anchor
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
        operation.custom(
            None,
            layout.bounds(),
            tree.state.downcast_mut::<Composition>(),
        );
        self.anchor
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
        tree.state.downcast_mut::<Composition>().track(event);
        self.anchor.as_widget_mut().update(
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

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.anchor.as_widget().mouse_interaction(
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
        self.anchor.as_widget().draw(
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
        let mut children = tree.children.iter_mut();
        let anchor_tree = children.next()?;
        let Some(panel) = self.panel.as_mut() else {
            return self.anchor.as_widget_mut().overlay(
                anchor_tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        };
        Some(overlay::Element::new(Box::new(Floating {
            panel,
            tree: children.next()?,
            composition: tree.state.downcast_mut(),
            anchor: layout.bounds() + translation,
            placement: self.placement,
            on_dismiss: self.on_dismiss.clone(),
        })))
    }
}

impl<'a, M: Clone + 'a> From<Popup<'a, M>> for Element<'a, M> {
    fn from(widget: Popup<'a, M>) -> Self {
        Element::new(widget)
    }
}

struct Floating<'a, 'b, M> {
    panel: &'b mut Panel<'a, M>,
    tree: &'b mut Tree,
    composition: &'b mut Composition,
    anchor: Rectangle,
    placement: Placement,
    on_dismiss: M,
}

impl<M: Clone> Floating<'_, '_, M> {
    fn press(&mut self, pressed: Pressed, shell: &mut Shell<'_, M>) {
        shell.capture_event();
        match pressed {
            Pressed::Step(step) => self.step(step, shell),
            Pressed::Run => {
                let action = self
                    .panel
                    .highlight
                    .and_then(|index| self.panel.actions.get(index)?.clone());
                if let Some(action) = action {
                    shell.publish(action);
                }
            }
            Pressed::Swallow => {}
        }
    }

    fn step(&mut self, step: Step, shell: &mut Shell<'_, M>) {
        if let Some(index) = target(&self.panel.actions, self.panel.highlight, step) {
            self.highlight(index, shell);
        }
    }

    fn follow(&mut self, at: Point, rows: Layout<'_>, shell: &mut Shell<'_, M>) {
        let hovered = rows
            .children()
            .zip(&self.panel.actions)
            .position(|(row, action)| action.is_some() && row.bounds().contains(at));
        if let Some(index) = hovered {
            self.highlight(index, shell);
        }
    }

    fn highlight(&mut self, index: usize, shell: &mut Shell<'_, M>) {
        if self.panel.highlight != Some(index) {
            self.panel.highlight = Some(index);
            shell.publish((self.panel.on_highlight)(index));
        }
    }
}

pub(crate) fn place(placement: Placement, anchor: Rectangle, panel: Size, window: Size) -> Point {
    let wanted = match placement {
        Placement::BelowEnd => Point::new(
            anchor.x + anchor.width - panel.width,
            anchor.y + anchor.height + GAP,
        ),
        Placement::At(point) => point,
    };
    Point::new(
        wanted.x.min(window.width - panel.width).max(0.0),
        wanted.y.min(window.height - panel.height).max(0.0),
    )
}

impl<M: Clone> overlay::Overlay<M, Theme, Renderer> for Floating<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let node = self
            .panel
            .element
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let at = place(self.placement, self.anchor, node.size(), bounds);
        layout::Node::with_children(bounds, vec![node.move_to(at)])
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let Some(panel) = layout.children().next() else {
            return;
        };
        self.panel.element.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            panel,
            cursor,
            &layout.bounds(),
        );
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(panel) = layout.children().next() {
            self.panel
                .element
                .as_widget_mut()
                .operate(self.tree, panel, renderer, operation);
        }
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let Some(panel) = layout.children().next() else {
            return;
        };
        self.composition.track(event);
        if let Event::Keyboard(event) = event {
            if let Some(pressed) = keys::read(event, self.composition.active) {
                self.press(pressed, shell);
            }
            return;
        }
        if let Event::Mouse(mouse::Event::CursorMoved { .. }) = event
            && let Some((at, rows)) = cursor.position().zip(panel.children().next())
        {
            self.follow(at, rows, shell);
        }
        self.panel.element.as_widget_mut().update(
            self.tree,
            event,
            panel,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
        if shell.is_event_captured() {
            return;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) if !cursor.is_over(panel.bounds()) => {
                shell.publish(self.on_dismiss.clone());
                shell.capture_event();
            }
            Event::Mouse(_) | Event::Touch(_) => shell.capture_event(),
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let interaction =
            layout
                .children()
                .next()
                .map_or_else(mouse::Interaction::default, |panel| {
                    self.panel.element.as_widget().mouse_interaction(
                        self.tree,
                        panel,
                        cursor,
                        &layout.bounds(),
                        renderer,
                    )
                });
        if interaction == mouse::Interaction::None {
            mouse::Interaction::Idle
        } else {
            interaction
        }
    }
}
