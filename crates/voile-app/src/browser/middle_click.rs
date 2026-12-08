use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse};

pub(crate) struct MiddleClick<'a, M> {
    content: Element<'a, M>,
    before: M,
    after: M,
}

pub(crate) fn middle_click<'a, M: Clone + 'a>(
    content: impl Into<Element<'a, M>>,
    before: M,
    after: M,
) -> MiddleClick<'a, M> {
    MiddleClick {
        content: content.into(),
        before,
        after,
    }
}

fn as_left_button(event: &Event) -> Option<Event> {
    match event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => Some(Event::Mouse(
            mouse::Event::ButtonPressed(mouse::Button::Left),
        )),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle)) => Some(Event::Mouse(
            mouse::Event::ButtonReleased(mouse::Button::Left),
        )),
        _ => None,
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for MiddleClick<'_, M> {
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
        let over_link = || {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            ) == mouse::Interaction::Pointer
        };
        let Some(left) = as_left_button(event).filter(|_| over_link()) else {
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
            return;
        };
        let released = matches!(left, Event::Mouse(mouse::Event::ButtonReleased(_)));
        if released {
            shell.publish(self.before.clone());
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            &left,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if released {
            shell.publish(self.after.clone());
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

impl<'a, M: Clone + 'a> From<MiddleClick<'a, M>> for Element<'a, M> {
    fn from(widget: MiddleClick<'a, M>) -> Self {
        Element::new(widget)
    }
}
