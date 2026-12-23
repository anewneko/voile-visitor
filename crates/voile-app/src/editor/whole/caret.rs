use std::any::Any;

use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Operation, operate};
use iced::widget::Id;
use iced::widget::operation::{self, AbsoluteOffset};
use iced::{Rectangle, Task, Vector};

use crate::editor::Message;
use crate::render::{Asked, Page};

const MARGIN: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sight {
    caret: Rectangle,
    top: f32,
    height: f32,
}

impl Sight {
    fn target(self) -> Option<f32> {
        let above = self.caret.y - MARGIN;
        let below = self.caret.y + self.caret.height + MARGIN;
        if above < self.top {
            let top = above.max(0.0);
            (top < self.top).then_some(top)
        } else if below > self.top + self.height {
            Some(below - self.height)
        } else {
            None
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "視窗高度除以行高，已夾在小範圍內"
    )]
    fn rows(self) -> u16 {
        (self.height / self.caret.height - 1.0).clamp(1.0, 1000.0) as u16
    }
}

struct Look {
    scroll: Id,
    caret: Id,
    viewport: Option<(Rectangle, Rectangle, Vector)>,
    found: Option<Rectangle>,
}

impl Operation<Sight> for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Sight>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.caret) {
            self.found = Some(bounds);
        }
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(asked) = state.downcast_mut::<Asked>() {
            asked.0 = true;
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.scroll) {
            self.viewport = Some((bounds, content, translation));
        }
    }

    fn finish(&self) -> Outcome<Sight> {
        match (self.viewport, self.found) {
            (Some((bounds, content, translation)), Some(caret)) => Outcome::Some(Sight {
                caret: Rectangle {
                    y: caret.y - content.y,
                    ..caret
                },
                top: translation.y,
                height: bounds.height,
            }),
            _ => Outcome::None,
        }
    }
}

fn look(page: &Page, caret: &Id) -> Task<Sight> {
    operate(Look {
        scroll: page.scroll_id().clone(),
        caret: caret.clone(),
        viewport: None,
        found: None,
    })
}

pub(super) fn reveal(page: &Page, caret: &Id) -> Task<Message> {
    let scroll = page.scroll_id().clone();
    look(page, caret).then(move |sight| match sight.target() {
        Some(y) => operation::scroll_to(
            scroll.clone(),
            AbsoluteOffset {
                x: None,
                y: Some(y),
            },
        ),
        None => Task::none(),
    })
}

pub(super) fn turn_page(page: &Page, caret: &Id, down: bool, select: bool) -> Task<Message> {
    look(page, caret).map(move |sight| Message::MoveRows {
        rows: sight.rows(),
        down,
        select,
    })
}
