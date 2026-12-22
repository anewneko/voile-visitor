use std::time::Duration;

use iced::keyboard::{self, Key, Location, Modifiers, key};
use iced::{Event, Point, mouse, window};
use iced_test::core::time;

use super::lab::{Lab, ORIGIN, WINDOW};
use crate::editor::inline::state::{Action, Inline};

const SOURCE: &str = "**粗體** and plain words";

fn start() -> Point {
    Point::new(ORIGIN.x + 2.0, ORIGIN.y + 4.0)
}

fn far_right() -> Point {
    Point::new(ORIGIN.x + 400.0, ORIGIN.y + 4.0)
}

fn ctrl(c: &str, code: key::Code) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Character(c.into()),
        modified_key: Key::Character(c.into()),
        physical_key: key::Physical::Code(code),
        location: Location::Standard,
        modifiers: Modifiers::CTRL,
        text: None,
        repeat: false,
    })
}

fn shift(pressed: bool) -> Event {
    let modifiers = if pressed {
        Modifiers::SHIFT
    } else {
        Modifiers::empty()
    };
    Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers))
}

fn redraw() -> Event {
    Event::Window(window::Event::RedrawRequested(time::Instant::now()))
}

#[test]
fn double_click_selects_the_word_inside_hidden_markers() {
    let mut lab = Lab::new(Inline::at(SOURCE, SOURCE.len()));
    lab.click(start());
    let actions = lab.click(start());
    assert!(
        matches!(actions.as_slice(), [Action::SelectWord { .. }]),
        "{actions:?}"
    );
    let word = SOURCE.find("粗體").unwrap();
    assert_eq!(lab.inline.selection(), Some(word..word + "粗體".len()));
}

#[test]
fn triple_click_selects_the_whole_block() {
    let mut lab = Lab::new(Inline::at(SOURCE, 0));
    lab.click(start());
    lab.click(start());
    let actions = lab.click(start());
    assert_eq!(actions, vec![Action::SelectAll]);
    assert_eq!(lab.inline.selection(), Some(0..SOURCE.len()));
}

#[test]
fn shift_click_extends_the_selection_from_the_cursor() {
    let mut lab = Lab::new(Inline::at(SOURCE, SOURCE.len()));
    lab.click(start());
    let from = lab.inline.cursor();
    lab.events(&[shift(true)]);
    let actions = lab.click(far_right());
    assert!(
        matches!(actions.first(), Some(Action::Place { select: true, .. })),
        "{actions:?}"
    );
    let selection = lab.inline.selection().expect("應有選取");
    assert_eq!(selection.start, from);
    assert!(
        selection.end > SOURCE.find("plain").unwrap(),
        "{selection:?}"
    );
    lab.events(&[shift(false)]);
}

#[test]
fn pending_click_places_the_cursor_once_on_the_next_redraw() {
    let mut lab = Lab::new(Inline::at(SOURCE, 0));
    assert!(
        lab.events(&[redraw()]).0.is_empty(),
        "沒有 pending 時不放游標"
    );
    lab.pending = Some(Point::new(400.0, 4.0));
    let (actions, ime) = lab.events(&[redraw()]);
    assert!(
        matches!(actions.as_slice(), [Action::Place { select: false, .. }]),
        "{actions:?}"
    );
    assert!(lab.inline.cursor() > SOURCE.find("plain").unwrap());
    assert!(ime.is_some(), "放好游標後就取得焦點，要求輸入法");
    let (again, _) = lab.events(&[redraw()]);
    assert!(again.is_empty(), "同一個 pending 不重送：{again:?}");
}

#[test]
fn copy_and_cut_write_the_markdown_source_and_paste_reads_it() {
    let mut lab = Lab::new(Inline::at(SOURCE, 0));
    lab.click(start());
    lab.events(&[ctrl("a", key::Code::KeyA)]);
    let (actions, _) = lab.events(&[ctrl("c", key::Code::KeyC)]);
    assert!(actions.is_empty(), "{actions:?}");
    assert_eq!(lab.clipboard.0.as_deref(), Some(SOURCE));
    assert_eq!(lab.inline.source(), SOURCE);

    lab.events(&[ctrl("x", key::Code::KeyX)]);
    assert_eq!(lab.inline.source(), "");
    assert_eq!(lab.clipboard.0.as_deref(), Some(SOURCE));

    lab.clipboard.0 = Some("*斜* 文".to_owned());
    let (actions, _) = lab.events(&[ctrl("v", key::Code::KeyV)]);
    assert_eq!(actions, vec![Action::Paste("*斜* 文".to_owned())]);
    assert_eq!(lab.inline.source(), "*斜* 文");
}

#[test]
fn double_click_past_the_end_selects_the_last_word() {
    let mut lab = Lab::new(Inline::at(SOURCE, 0));
    lab.click(far_right());
    lab.click(far_right());
    let word = SOURCE.find("words").unwrap();
    assert_eq!(lab.inline.selection(), Some(word..SOURCE.len()));
}

#[test]
fn dragging_past_the_bottom_edge_scrolls_and_keeps_selecting() {
    let mut lab = Lab::new(Inline::at(SOURCE, SOURCE.len()));
    let inside = mouse::Cursor::Available(start());
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    lab.events_at(&[press], inside);
    let below = Point::new(ORIGIN.x + 100.0, WINDOW.height + 10.0);
    let outside = mouse::Cursor::Available(below);
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: below });
    lab.events_at(&[moved], outside);
    lab.events_at(&[redraw()], outside);
    std::thread::sleep(Duration::from_millis(20));
    let (actions, _) = lab.events_at(&[redraw()], outside);
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::Scroll(dy) if *dy > 0.0)),
        "{actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::Place { select: true, .. })),
        "{actions:?}"
    );
    assert!(lab.inline.selection().is_some());
}
