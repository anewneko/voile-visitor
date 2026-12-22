use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse};

use super::ZoomMessage;
use crate::browser::Message;

const PIXELS_PER_LINE: f32 = 60.0;

pub(in crate::browser) struct ZoomWheel<'a> {
    content: Element<'a, Message>,
    ctrl: bool,
}

#[derive(Default)]
struct Turned(f32);

pub(in crate::browser) fn wheel<'a>(
    content: impl Into<Element<'a, Message>>,
    ctrl: bool,
) -> ZoomWheel<'a> {
    ZoomWheel {
        content: content.into(),
        ctrl,
    }
}

fn lines(delta: mouse::ScrollDelta) -> f32 {
    match delta {
        mouse::ScrollDelta::Lines { y, .. } => y,
        mouse::ScrollDelta::Pixels { y, .. } => y / PIXELS_PER_LINE,
    }
}

fn turn(tree: &mut Tree, delta: mouse::ScrollDelta) -> Option<Message> {
    let turned = tree.state.downcast_mut::<Turned>();
    turned.0 += lines(delta);
    let step = if turned.0 >= 1.0 {
        ZoomMessage::Larger
    } else if turned.0 <= -1.0 {
        ZoomMessage::Smaller
    } else {
        return None;
    };
    turned.0 = 0.0;
    Some(Message::Zoom(step))
}

impl Widget<Message, Theme, Renderer> for ZoomWheel<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Turned>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Turned::default())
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && self.ctrl
            && cursor.is_over(layout.bounds())
        {
            if let Some(message) = turn(tree, *delta) {
                shell.publish(message);
            }
            shell.capture_event();
            return;
        }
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
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a> From<ZoomWheel<'a>> for Element<'a, Message> {
    fn from(widget: ZoomWheel<'a>) -> Self {
        Element::new(widget)
    }
}
