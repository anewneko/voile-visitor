use iced::keyboard::{self, Key, Location, Modifiers, key};
use iced::{Event, Point};
use iced_test::core::input_method;

use super::lab::{Lab, ORIGIN};
use crate::editor::inline::state::{Action, Inline};

const SOURCE: &str = "中文 **粗體 bold** 與 `code` 混排";

fn ime(event: input_method::Event) -> Event {
    Event::InputMethod(event)
}

fn press(named: key::Named, modifiers: Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(named),
        modified_key: Key::Named(named),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}

fn focused(cursor: usize) -> Lab {
    let mut lab = Lab::new(Inline::at(SOURCE, cursor));
    lab.click(Point::new(ORIGIN.x + 2.0, ORIGIN.y + 4.0));
    lab
}

#[test]
fn unfocused_editor_does_not_request_the_input_method() {
    let mut lab = Lab::new(Inline::at(SOURCE, 0));
    assert!(lab.ime_cursor().is_none());
}

#[test]
fn clicking_focuses_and_places_the_cursor_near_the_click() {
    let mut lab = Lab::new(Inline::at(SOURCE, SOURCE.len()));
    let actions = lab.click(Point::new(ORIGIN.x + 2.0, ORIGIN.y + 4.0));
    assert!(
        matches!(actions.as_slice(), [Action::Place { display: 0, .. }]),
        "{actions:?}"
    );
    assert_eq!(lab.inline.cursor(), 0);
    let area = lab.ime_cursor().expect("聚焦後要求輸入法");
    assert!((area.x - ORIGIN.x).abs() < 1.0, "{area:?}");
    assert!((area.y - ORIGIN.y).abs() < 1.0, "{area:?}");
}

#[test]
fn input_method_area_follows_the_caret_across_styled_text() {
    let mut lab = focused(0);
    let start = lab.ime_cursor().unwrap();
    let end = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key::Named::End),
        modified_key: Key::Named(key::Named::End),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    lab.events(&[end]);
    assert_eq!(lab.inline.cursor(), SOURCE.len());
    let far = lab.ime_cursor().unwrap();
    assert!(far.x > start.x + 100.0, "{start:?} → {far:?}");
    lab.events(&[press(key::Named::ArrowLeft, Modifiers::empty())]);
    let back = lab.ime_cursor().unwrap();
    assert!(back.x < far.x, "{far:?} → {back:?}");
}

#[test]
fn preedit_is_drawn_in_line_and_moves_the_input_method_area() {
    let bold_end = SOURCE.find(" bold").unwrap() + " bold".len();
    let mut lab = focused(0);
    lab.inline = Inline::at(SOURCE, bold_end);
    let before = lab.ime_cursor().unwrap();
    let (actions, _) = lab.events(&[
        ime(input_method::Event::Opened),
        ime(input_method::Event::Preedit("ㄊㄞˊ".to_owned(), Some(8..8))),
    ]);
    assert_eq!(actions.len(), 1, "{actions:?}");
    assert_eq!(lab.inline.source(), SOURCE);
    let composing = lab.ime_cursor().unwrap();
    assert!(composing.x > before.x + 10.0, "{before:?} → {composing:?}");
    lab.events(&[
        ime(input_method::Event::Preedit(String::new(), None)),
        ime(input_method::Event::Commit("台".to_owned())),
    ]);
    assert_eq!(lab.inline.source(), SOURCE.replace(" bold**", " bold台**"));
    let after = lab.ime_cursor().unwrap();
    assert!(after.x > before.x, "{before:?} → {after:?}");
}

#[test]
fn keys_are_ignored_until_the_editor_has_focus() {
    let mut lab = Lab::new(Inline::at(SOURCE, 0));
    let (actions, _) = lab.events(&[press(key::Named::ArrowRight, Modifiers::empty())]);
    assert_eq!(actions, Vec::<Action>::new());
    let mut lab = focused(0);
    let (actions, _) = lab.events(&[press(key::Named::ArrowRight, Modifiers::SHIFT)]);
    assert_eq!(
        actions,
        vec![Action::Right {
            select: true,
            word: false
        }]
    );
    assert!(lab.inline.selection().is_some());
}
