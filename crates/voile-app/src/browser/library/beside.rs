use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::{Element, Event, Fill, Length, Rectangle, Renderer, Shrink, Size, Theme, Vector, mouse};

const GAP: f32 = 6.0;

pub(crate) struct Beside<'a, M> {
    parts: [Element<'a, M>; 2],
}

pub(crate) fn beside<'a, M>(
    name: impl Into<Element<'a, M>>,
    mark: impl Into<Element<'a, M>>,
) -> Beside<'a, M> {
    Beside {
        parts: [name.into(), mark.into()],
    }
}

impl<M> Widget<M, Theme, Renderer> for Beside<'_, M> {
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let [name, mark] = &mut self.parts;
        let max = limits.max();
        let free = layout::Limits::new(Size::ZERO, max);
        let mark = mark
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, &free);
        let room = (max.width - mark.size().width - GAP).max(0.0);
        let room = layout::Limits::new(Size::ZERO, Size::new(room, max.height));
        let name = name
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &room);
        let height = name.size().height;
        let at = (name.size().width + GAP, (height - mark.size().height) / 2.0);
        layout::Node::with_children(Size::new(max.width, height), vec![name, mark.move_to(at)])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((part, tree), layout) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            part.as_widget_mut()
                .operate(tree, layout, renderer, operation);
        }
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
        for ((part, tree), layout) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            part.as_widget_mut().update(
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
        self.parts
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((part, tree), layout)| {
                part.as_widget()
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
        for ((part, tree), layout) in self.parts.iter().zip(&tree.children).zip(layout.children()) {
            part.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
        let [_, mark] = &mut self.parts;
        mark.as_widget_mut().overlay(
            &mut tree.children[1],
            layout.child(1),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, M: 'a> From<Beside<'a, M>> for Element<'a, M> {
    fn from(widget: Beside<'a, M>) -> Self {
        Element::new(widget)
    }
}
