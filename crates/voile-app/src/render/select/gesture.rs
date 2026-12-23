use std::time::{Duration, Instant};

use iced::{Point, Vector};

use super::Spot;

pub(crate) const DRAG_DISTANCE: f32 = 4.0;
pub(super) const CLICK_DELAY: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) enum Drag {
    #[default]
    Idle,
    Pressed {
        origin: Point,
        anchor: Spot,
        link: bool,
    },
    Dragging {
        anchor: Spot,
        focus: Spot,
    },
    Held,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Press {
    pub at: Instant,
    pub origin: Point,
    pub count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pending {
    pub origin: Point,
    pub translation: Vector,
    pub due: Instant,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Gesture {
    pub drag: Drag,
    pub last_press: Option<Press>,
    pub pending: Option<Pending>,
    pub shift: bool,
    pub pointer: Option<Point>,
    pub last_frame: Option<Instant>,
    pub base: Option<Spot>,
}

impl Gesture {
    pub(super) fn press(&mut self, origin: Point, now: Instant, interval: Duration) -> u8 {
        let count = match self.last_press {
            Some(last)
                if now.saturating_duration_since(last.at) <= interval
                    && last.origin.distance(origin) <= DRAG_DISTANCE =>
            {
                (last.count + 1).min(3)
            }
            _ => 1,
        };
        self.last_press = Some(Press {
            at: now,
            origin,
            count,
        });
        count
    }

    pub(super) fn click_due(&self, interval: Duration) -> Option<Instant> {
        self.last_press
            .map(|press| press.at + interval.min(CLICK_DELAY))
    }

    pub(super) fn release(&mut self) -> Drag {
        self.pointer = None;
        self.last_frame = None;
        std::mem::take(&mut self.drag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_millis(500);

    #[test]
    fn quick_presses_at_the_same_place_count_up_to_three() {
        let mut gesture = Gesture::default();
        let start = Instant::now();
        let at = Point::new(10.0, 10.0);
        assert_eq!(gesture.press(at, start, INTERVAL), 1);
        assert_eq!(gesture.press(at, start + INTERVAL / 2, INTERVAL), 2);
        assert_eq!(gesture.press(at, start + INTERVAL, INTERVAL), 3);
        assert_eq!(gesture.press(at, start + INTERVAL * 2, INTERVAL), 3);
    }

    #[test]
    fn slow_or_distant_presses_start_over() {
        let mut gesture = Gesture::default();
        let start = Instant::now();
        let at = Point::new(10.0, 10.0);
        assert_eq!(gesture.press(at, start, INTERVAL), 1);
        assert_eq!(gesture.press(at, start + INTERVAL * 2, INTERVAL), 1);
        let far = Point::new(10.0 + DRAG_DISTANCE * 2.0, 10.0);
        assert_eq!(gesture.press(far, start + INTERVAL * 2, INTERVAL), 1);
    }

    #[test]
    fn a_click_settles_after_the_delay_or_a_shorter_system_interval() {
        let mut gesture = Gesture::default();
        assert_eq!(gesture.click_due(INTERVAL), None);
        let start = Instant::now();
        gesture.press(Point::ORIGIN, start, INTERVAL);
        assert_eq!(gesture.click_due(INTERVAL), Some(start + CLICK_DELAY));
        let short = CLICK_DELAY / 2;
        assert_eq!(gesture.click_due(short), Some(start + short));
    }
}
