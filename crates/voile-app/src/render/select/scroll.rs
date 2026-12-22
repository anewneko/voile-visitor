use std::time::Duration;

use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::Scrollable;
use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::widget::Id;
use iced::{Point, Rectangle, Vector};

const EDGE: f32 = 16.0;
const SPEED_PER_PIXEL: f32 = 20.0;
const MAX_SPEED: f32 = 4000.0;

pub(crate) fn speed(bounds: Rectangle, at: Point) -> f32 {
    let top = bounds.y + EDGE;
    let bottom = bounds.y + bounds.height - EDGE;
    let overshoot = if at.y < top {
        at.y - top
    } else if at.y > bottom {
        at.y - bottom
    } else {
        0.0
    };
    (overshoot * SPEED_PER_PIXEL).clamp(-MAX_SPEED, MAX_SPEED)
}

pub(crate) fn inside(bounds: Rectangle, at: Point) -> Point {
    let top = bounds.y + 1.0;
    let bottom = (bounds.y + bounds.height - 1.0).max(top);
    Point::new(at.x, at.y.clamp(top, bottom))
}

pub(crate) fn distance(speed: f32, elapsed: Duration) -> f32 {
    speed * elapsed.as_secs_f32()
}

pub(super) struct ScrollBy {
    dy: f32,
    done: bool,
}

impl ScrollBy {
    pub(super) fn new(dy: f32) -> Self {
        Self { dy, done: false }
    }
}

impl Operation for ScrollBy {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if !self.done {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if !self.done {
            state.scroll_by(
                AbsoluteOffset { x: 0.0, y: self.dy },
                bounds,
                content_bounds,
            );
            self.done = true;
        }
    }
}

#[derive(Default)]
pub(super) struct Translation(pub Option<Vector>);

impl Operation for Translation {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.0.is_none() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.0.get_or_insert(translation);
    }
}

#[cfg(test)]
mod tests {
    use iced::Size;

    use super::*;

    #[test]
    fn scrolling_starts_near_the_edges_and_speeds_up_past_them() {
        let bounds = Rectangle::new(Point::new(0.0, 100.0), Size::new(500.0, 400.0));
        assert!(speed(bounds, Point::new(10.0, 300.0)).abs() < f32::EPSILON);
        assert!(speed(bounds, Point::new(10.0, 110.0)) < 0.0);
        assert!(speed(bounds, Point::new(10.0, 495.0)) > 0.0);
        assert!(speed(bounds, Point::new(10.0, 560.0)) > speed(bounds, Point::new(10.0, 495.0)));
        assert!((speed(bounds, Point::new(10.0, 99_999.0)) - MAX_SPEED).abs() < f32::EPSILON);
    }
}
