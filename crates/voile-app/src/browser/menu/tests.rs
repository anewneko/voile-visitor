use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Event, Key, Location, Modifiers, key::Named};
use iced::widget::button::Status;
use iced::{Point, Rectangle, Size};

use super::keys::{Pressed, Step, read, target};
use super::list::item_style;
use super::popup::{Placement, place};
use crate::theme;

const WINDOW: Size = Size::new(1000.0, 700.0);

#[test]
fn below_end_lines_up_the_right_edges_under_the_anchor() {
    let anchor = Rectangle::new(Point::new(900.0, 40.0), Size::new(40.0, 28.0));
    let at = place(Placement::BelowEnd, anchor, Size::new(248.0, 300.0), WINDOW);
    assert_eq!(at, Point::new(692.0, 72.0));
}

#[test]
fn popups_stay_inside_the_window() {
    let anchor = Rectangle::new(Point::ORIGIN, Size::ZERO);
    let panel = Size::new(248.0, 300.0);
    assert_eq!(
        place(
            Placement::At(Point::new(900.0, 650.0)),
            anchor,
            panel,
            WINDOW
        ),
        Point::new(752.0, 400.0)
    );
    assert_eq!(
        place(Placement::At(Point::new(-5.0, 10.0)), anchor, panel, WINDOW),
        Point::new(0.0, 10.0)
    );
    assert_eq!(
        place(
            Placement::At(Point::new(50.0, 50.0)),
            anchor,
            Size::new(1200.0, 900.0),
            WINDOW
        ),
        Point::ORIGIN
    );
}

#[test]
fn steps_skip_what_cannot_run_and_wrap_around() {
    let actions = [None, Some(()), None, None, Some(()), Some(()), None];
    let go = |from, step| target(&actions, from, step);
    assert_eq!(go(Some(1), Step::Down), Some(4));
    assert_eq!(go(Some(5), Step::Down), Some(1));
    assert_eq!(go(Some(4), Step::Up), Some(1));
    assert_eq!(go(Some(1), Step::Up), Some(5));
    assert_eq!(go(Some(4), Step::First), Some(1));
    assert_eq!(go(Some(4), Step::Last), Some(5));
    assert_eq!(go(None, Step::Down), Some(1));
    assert_eq!(go(None, Step::Up), Some(5));
    for step in [Step::Up, Step::Down, Step::First, Step::Last] {
        assert_eq!(target::<()>(&[None, None], None, step), None);
        assert_eq!(target(&[None, Some(())], Some(1), step), Some(1));
    }
}

fn press(key: Named, modifiers: Modifiers, repeat: bool) -> Event {
    Event::KeyPressed {
        key: Key::Named(key),
        modified_key: Key::Named(key),
        physical_key: Physical::Code(Code::Enter),
        location: Location::Standard,
        modifiers,
        text: None,
        repeat,
    }
}

#[test]
fn held_and_modified_keys_are_swallowed_without_running() {
    let plain = Modifiers::empty();
    for key in [Named::Enter, Named::Space] {
        assert_eq!(read(&press(key, plain, false), false), Some(Pressed::Run));
        assert_eq!(
            read(&press(key, plain, true), false),
            Some(Pressed::Swallow)
        );
    }
    assert_eq!(
        read(&press(Named::ArrowDown, plain, true), false),
        Some(Pressed::Step(Step::Down))
    );
    for key in [Named::ArrowDown, Named::Home, Named::Enter, Named::Space] {
        assert_eq!(
            read(&press(key, Modifiers::SHIFT, false), false),
            Some(Pressed::Swallow)
        );
        assert_eq!(read(&press(key, plain, false), true), None);
    }
    assert_eq!(read(&press(Named::Tab, plain, false), false), None);
}

#[test]
fn the_mouse_never_draws_a_second_highlight() {
    for dark in [false, true] {
        let theme = theme::theme(dark);
        let idle = item_style(&theme, Status::Active, false);
        assert_eq!(item_style(&theme, Status::Hovered, false), idle);
        assert_eq!(item_style(&theme, Status::Pressed, false), idle);
        assert_ne!(item_style(&theme, Status::Hovered, true), idle);
    }
}
