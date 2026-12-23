use iced::advanced::input_method;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::operation;
use iced::{Event, Point, mouse};

use super::completion::{key, press};
use super::harness::{Files, Harness};
use super::split::click;
use super::tag_picker::{WINDOW, input, open, shelf};
use super::tagging::{on_disk, source};
use crate::browser::Message;
use crate::editor;
use crate::render::Zoom;

const NONE: Modifiers = Modifiers::empty();

fn write(harness: &mut Harness, text: &str) {
    for letter in text.chars() {
        let letter = letter.to_string();
        let event = key(Key::Character(letter.as_str().into()), Some(&letter), NONE);
        harness.interact(&[event], mouse::Cursor::Unavailable);
    }
}

fn typed(harness: &Harness) -> &str {
    harness.browser.tagging.typed().expect("小視窗開著")
}

fn command(harness: &mut Harness, letter: &str) {
    let held = |modifiers| Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers));
    let event = key(Key::Character(letter.into()), None, Modifiers::COMMAND);
    harness.interact(
        &[held(Modifiers::COMMAND), event, held(NONE)],
        mouse::Cursor::Unavailable,
    );
}

#[test]
fn typing_starts_at_once_and_enter_adds_the_tag() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n");
    open(&mut harness);
    write(&mut harness, "new");
    assert_eq!(typed(&harness), "new");
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [new]\n---\n# 文件\n");
    assert_eq!(typed(&harness), "");
    write(&mut harness, "two");
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [new, two]\n---\n# 文件\n");
}

#[test]
fn arrows_choose_and_enter_toggles_the_chosen_tag() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n");
    open(&mut harness);
    press(&mut harness, Named::ArrowDown, NONE);
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [Rust]\n---\n# 文件\n");
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "# 文件\n");
    press(&mut harness, Named::ArrowUp, NONE);
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [設計]\n---\n# 文件\n");
    write(&mut harness, "r");
    press(&mut harness, Named::ArrowDown, NONE);
    press(&mut harness, Named::ArrowDown, NONE);
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [設計, Rust]\n---\n# 文件\n");
    write(&mut harness, "x");
    assert_eq!(typed(&harness), "x");
    press(&mut harness, Named::ArrowDown, NONE);
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [設計, Rust, x]\n---\n# 文件\n");
}

#[test]
fn a_running_composition_keeps_its_keys() {
    let files = Files::new();
    let (mut harness, path) = shelf(&files, "# 文件\n");
    open(&mut harness);
    let nowhere = mouse::Cursor::Unavailable;
    let preedit =
        |text: &str| Event::InputMethod(input_method::Event::Preedit(text.to_owned(), None));
    harness.interact(
        &[
            Event::InputMethod(input_method::Event::Opened),
            preedit("ㄅㄧ"),
        ],
        nowhere,
    );
    for named in [
        Named::ArrowDown,
        Named::Enter,
        Named::ArrowUp,
        Named::Enter,
        Named::Escape,
    ] {
        press(&mut harness, named, NONE);
        assert!(harness.browser.tagging.is_open(), "{named:?}");
        assert_eq!(on_disk(&path), "# 文件\n");
    }
    let commit = Event::InputMethod(input_method::Event::Commit("筆".to_owned()));
    harness.interact(&[preedit(""), commit], nowhere);
    assert_eq!(typed(&harness), "筆");
    press(&mut harness, Named::ArrowDown, NONE);
    press(&mut harness, Named::Enter, NONE);
    assert_eq!(on_disk(&path), "---\ntags: [筆]\n---\n# 文件\n");
    press(&mut harness, Named::Escape, NONE);
    assert!(!harness.browser.tagging.is_open());
}

#[test]
fn escape_closes_only_the_window() {
    let files = Files::new();
    let (mut harness, _) = shelf(&files, "# 文件\n\n本文\n");
    harness.send(Message::SelectAllKey);
    assert!(harness.loaded().page.has_selection());
    open(&mut harness);
    press(&mut harness, Named::Escape, NONE);
    assert!(!harness.browser.tagging.is_open());
    assert!(harness.loaded().page.has_selection());
    press(&mut harness, Named::Escape, NONE);
    assert!(!harness.loaded().page.has_selection());
}

#[test]
fn escape_gives_the_keyboard_back_to_the_open_block() {
    let files = Files::new();
    let (mut harness, _) = shelf(&files, "# 文件\n\n本文\n");
    harness.type_at_start(1, "");
    harness.drive(operation::focus(iced::widget::Id::new(editor::EDITOR_ID)));
    open(&mut harness);
    press(&mut harness, Named::Escape, NONE);
    write(&mut harness, "x");
    assert!(source(&harness).contains('x'));
}

#[test]
fn text_shortcuts_belong_to_the_input_and_others_close_the_window() {
    let files = Files::new();
    let (mut harness, _) = shelf(&files, "# 文件\n\n本文\n");
    open(&mut harness);
    write(&mut harness, "new");
    press(&mut harness, Named::Enter, NONE);
    let tagged = source(&harness).to_owned();
    write(&mut harness, "abc");
    for letter in ["z", "y", "c", "a"] {
        command(&mut harness, letter);
        assert_eq!(source(&harness), tagged);
        assert!(!harness.loaded().page.has_selection());
        assert_eq!(typed(&harness), "abc");
    }
    write(&mut harness, "d");
    assert_eq!(typed(&harness), "d");
    let before = harness.browser.zoom_level();
    command(&mut harness, "=");
    assert_ne!(harness.browser.zoom_level(), before);
    assert_ne!(harness.browser.zoom_level(), Zoom::default());
    assert_eq!(typed(&harness), "d");
    press(&mut harness, Named::F10, NONE);
    assert!(!harness.browser.tagging.is_open());
    assert!(harness.browser.menu);
}

#[test]
fn the_input_keeps_the_keyboard_after_clicks_in_the_window() {
    let files = Files::new();
    let (mut harness, _) = shelf(&files, "# 文件\n");
    open(&mut harness);
    let field = input(&harness.browser, WINDOW).expect("有輸入框");
    click(
        &mut harness,
        Point::new(field.x + 20.0, field.y + field.height + 4.0),
    );
    write(&mut harness, "a");
    assert_eq!(typed(&harness), "a");
}
