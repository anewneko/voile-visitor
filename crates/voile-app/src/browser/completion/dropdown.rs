use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::{Element, Event, Fill, Length, Rectangle, Renderer, Shrink, Size, Theme, Vector, mouse};

const GAP: f32 = 6.0;

pub(crate) struct Dropdown<'a, M> {
    panel: Option<Element<'a, M>>,
    on_step: fn(bool) -> M,
    on_dismiss: M,
}

pub(crate) fn dropdown<'a, M: Clone + 'a>(
    panel: Option<Element<'a, M>>,
    on_step: fn(bool) -> M,
    on_dismiss: M,
) -> Dropdown<'a, M> {
    Dropdown {
        panel,
        on_step,
        on_dismiss,
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Dropdown<'_, M> {
    fn children(&self) -> Vec<Tree> {
        self.panel.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let widgets: Vec<&dyn Widget<M, Theme, Renderer>> =
            self.panel.iter().map(Element::as_widget).collect();
        tree.diff_children(&widgets);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(limits.max().width, 0.0))
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        Some(overlay::Element::new(Box::new(Floating {
            panel: self.panel.as_mut()?,
            tree: tree.children.first_mut()?,
            anchor: layout.bounds() + translation,
            on_step: self.on_step,
            on_dismiss: self.on_dismiss.clone(),
        })))
    }
}

impl<'a, M: Clone + 'a> From<Dropdown<'a, M>> for Element<'a, M> {
    fn from(widget: Dropdown<'a, M>) -> Self {
        Element::new(widget)
    }
}

struct Floating<'a, 'b, M> {
    panel: &'b mut Element<'a, M>,
    tree: &'b mut Tree,
    anchor: Rectangle,
    on_step: fn(bool) -> M,
    on_dismiss: M,
}

impl<M: Clone> overlay::Overlay<M, Theme, Renderer> for Floating<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let top = self.anchor.y + GAP;
        let limits = layout::Limits::new(
            Size::ZERO,
            Size::new(self.anchor.width, (bounds.height - top).max(0.0)),
        );
        self.panel
            .as_widget_mut()
            .layout(self.tree, renderer, &limits)
            .move_to((self.anchor.x, top))
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.panel.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.panel
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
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
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event {
            match key {
                Key::Named(Named::ArrowDown) if modifiers.is_empty() => {
                    shell.publish((self.on_step)(true));
                    shell.capture_event();
                }
                Key::Named(Named::ArrowUp) if modifiers.is_empty() => {
                    shell.publish((self.on_step)(false));
                    shell.capture_event();
                }
                Key::Named(Named::Escape) => shell.capture_event(),
                _ => {}
            }
            return;
        }
        self.panel.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
        if shell.is_event_captured() {
            return;
        }
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) if !over => {
                shell.publish(self.on_dismiss.clone());
            }
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
                if over =>
            {
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        let interaction = self.panel.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        );
        if interaction == mouse::Interaction::None {
            mouse::Interaction::Idle
        } else {
            interaction
        }
    }
}
