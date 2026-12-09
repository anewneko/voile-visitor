use crate::session::{WindowState, WindowTracker};

const DEFAULT: (f32, f32) = (1100.0, 850.0);

fn normal(width: f32, height: f32, position: Option<(f32, f32)>) -> WindowState {
    WindowState {
        width,
        height,
        position,
        maximized: false,
    }
}

#[test]
fn records_size_and_position_once_settled() {
    let mut tracker = WindowTracker::new(None);
    tracker.resized(900.0, 600.0);
    tracker.moved(10.0, 20.0);
    assert_eq!(tracker.state(), None);
    tracker.settle(false);
    assert_eq!(
        tracker.state(),
        Some(normal(900.0, 600.0, Some((10.0, 20.0))))
    );
}

#[test]
fn maximizing_keeps_the_normal_geometry() {
    let mut tracker = WindowTracker::new(Some(normal(900.0, 600.0, Some((10.0, 20.0)))));
    tracker.resized(1920.0, 1040.0);
    tracker.moved(-8.0, -8.0);
    tracker.settle(true);
    assert_eq!(
        tracker.state(),
        Some(WindowState {
            width: 900.0,
            height: 600.0,
            position: Some((10.0, 20.0)),
            maximized: true,
        })
    );
    tracker.resized(900.0, 600.0);
    tracker.moved(10.0, 20.0);
    tracker.settle(false);
    assert_eq!(
        tracker.state(),
        Some(normal(900.0, 600.0, Some((10.0, 20.0))))
    );
}

#[test]
fn maximized_without_a_known_normal_size_uses_the_current_size() {
    let mut tracker = WindowTracker::new(None);
    tracker.resized(1920.0, 1040.0);
    tracker.settle(true);
    assert_eq!(
        tracker.state(),
        Some(WindowState {
            width: 1920.0,
            height: 1040.0,
            position: None,
            maximized: true,
        })
    );
}

#[test]
fn minimized_values_are_ignored() {
    let mut tracker = WindowTracker::new(Some(normal(900.0, 600.0, Some((10.0, 20.0)))));
    tracker.resized(0.0, 0.0);
    tracker.moved(-32000.0, -32000.0);
    tracker.settle(false);
    assert_eq!(
        tracker.state(),
        Some(normal(900.0, 600.0, Some((10.0, 20.0))))
    );
}

#[test]
fn settling_before_any_event_keeps_the_restored_state() {
    let restored = Some(normal(900.0, 600.0, None));
    let mut tracker = WindowTracker::new(restored);
    tracker.settle(false);
    assert_eq!(tracker.state(), restored);
    let mut empty = WindowTracker::new(None);
    empty.settle(false);
    assert_eq!(empty.state(), None);
}

#[test]
fn sanitizing_replaces_unusable_values() {
    let state = WindowState {
        width: 20.0,
        height: f32::NAN,
        position: Some((-32000.0, 5.0)),
        maximized: true,
    };
    assert_eq!(
        state.sanitized(DEFAULT),
        WindowState {
            width: DEFAULT.0,
            height: DEFAULT.1,
            position: None,
            maximized: true,
        }
    );
    let fine = WindowState {
        width: 800.0,
        height: 500.0,
        position: Some((-1500.0, 200.0)),
        maximized: false,
    };
    assert_eq!(fine.sanitized(DEFAULT), fine);
}
