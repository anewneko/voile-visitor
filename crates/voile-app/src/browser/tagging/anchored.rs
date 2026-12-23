use iced::advanced::widget::{Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};

use crate::browser::menu::{Composition, Placement, place};

const GAP: f32 = 4.0;

pub(super) struct Handlers<M> {
    pub(super) on_step: fn(bool) -> M,
    pub(super) on_submit: M,
    pub(super) on_compose: fn(bool) -> M,
    pub(super) on_press: M,
    pub(super) on_dismiss: M,
}

pub(super) struct Anchored<'a, M> {
    content: Element<'a, M>,
    panel: Option<Element<'a, M>>,
    anchor: Id,
    handlers: Handlers<M>,
}

pub(super) fn anchored<'a, M>(
    content: impl Into<Element<'a, M>>,
    panel: Option<Element<'a, M>>,
    anchor: Id,
    handlers: Handlers<M>,
) -> Anchored<'a, M> {
    Anchored {
        content: content.into(),
        panel,
        anchor,
        handlers,
    }
}

#[derive(Default)]
struct State {
    composition: Composition,
    at: Option<Point>,
}

impl<'a, M> Anchored<'a, M> {
    fn parts(&self) -> impl Iterator<Item = &Element<'a, M>> {
        std::iter::once(&self.content).chain(&self.panel)
    }
}

struct Find<'a> {
    id: &'a Id,
    found: Option<Rectangle>,
}

impl Operation for Find<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(self.id) {
            self.found = Some(bounds);
        }
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Anchored<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.parts().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        if self.panel.is_none() {
            tree.state.downcast_mut::<State>().at = None;
        }
        let widgets: Vec<&dyn Widget<M, Theme, Renderer>> =
            self.parts().map(Element::as_widget).collect();
        tree.diff_children(&widgets);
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
        tree.state.downcast_mut::<State>().composition.track(event);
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

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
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
        let state: &mut State = tree.state.downcast_mut();
        let mut children = tree.children.iter_mut();
        let content_tree = children.next()?;
        let Some(panel) = self.panel.as_mut() else {
            return self.content.as_widget_mut().overlay(
                content_tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        };
        let at = *state.at.get_or_insert_with(|| {
            let mut find = Find {
                id: &self.anchor,
                found: None,
            };
            self.content
                .as_widget_mut()
                .operate(content_tree, layout, renderer, &mut find);
            let anchor = find.found.unwrap_or_else(|| layout.bounds()) + translation;
            Point::new(anchor.x, anchor.y + anchor.height + GAP)
        });
        Some(overlay::Element::new(Box::new(Floating {
            panel,
            tree: children.next()?,
            composition: &mut state.composition,
            at,
            handlers: &self.handlers,
        })))
    }
}

impl<'a, M: Clone + 'a> From<Anchored<'a, M>> for Element<'a, M> {
    fn from(widget: Anchored<'a, M>) -> Self {
        Element::new(widget)
    }
}

struct Floating<'a, 'b, M> {
    panel: &'b mut Element<'a, M>,
    tree: &'b mut Tree,
    composition: &'b mut Composition,
    at: Point,
    handlers: &'b Handlers<M>,
}

impl<M: Clone> Floating<'_, '_, M> {
    fn takes_key(
        &self,
        key: &Key,
        modifiers: Modifiers,
        repeat: bool,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let Key::Named(named @ (Named::ArrowDown | Named::ArrowUp | Named::Enter | Named::Escape)) =
            key
        else {
            return false;
        };
        shell.capture_event();
        if self.composition.is_active() {
            return true;
        }
        match named {
            Named::ArrowDown if modifiers.is_empty() => {
                shell.publish((self.handlers.on_step)(true));
            }
            Named::ArrowUp if modifiers.is_empty() => {
                shell.publish((self.handlers.on_step)(false));
            }
            Named::Enter if !repeat => shell.publish(self.handlers.on_submit.clone()),
            _ => {}
        }
        true
    }
}

impl<M: Clone> overlay::Overlay<M, Theme, Renderer> for Floating<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let node = self
            .panel
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let at = place(
            Placement::At(self.at),
            Rectangle::default(),
            node.size(),
            bounds,
        );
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
        if let Some(panel) = layout.children().next() {
            self.panel.as_widget().draw(
                self.tree,
                renderer,
                theme,
                style,
                panel,
                cursor,
                &layout.bounds(),
            );
        }
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(panel) = layout.children().next() {
            self.panel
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
        let was_composing = self.composition.is_active();
        self.composition.track(event);
        let composing = self.composition.is_active();
        if composing != was_composing {
            shell.publish((self.handlers.on_compose)(composing));
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) = event
            && self.takes_key(key, *modifiers, *repeat, shell)
        {
            return;
        }
        self.panel.as_widget_mut().update(
            self.tree,
            event,
            panel,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                let message = if cursor.is_over(panel.bounds()) {
                    &self.handlers.on_press
                } else {
                    &self.handlers.on_dismiss
                };
                shell.publish(message.clone());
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
        let interaction = layout
            .children()
            .next()
            .map_or(mouse::Interaction::None, |panel| {
                self.panel.as_widget().mouse_interaction(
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
