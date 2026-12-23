use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::{Event, event, mouse, window};

use crate::browser::Message;
use crate::browser::completion::CompletionMessage;
use crate::browser::input::{shortcut, to_activity, to_message};
use crate::browser::session::SessionMessage;
use crate::browser::settings::{Section, SettingsMessage};

fn named(key: Named, modifiers: Modifiers) -> Option<Message> {
    shortcut(&Key::Named(key), None, modifiers)
}

fn latin(c: char, modifiers: Modifiers) -> Option<Message> {
    shortcut(&Key::Character(c.to_string().into()), Some(c), modifiers)
}

#[test]
fn alt_arrows_and_browser_keys_navigate_history() {
    assert_eq!(named(Named::ArrowLeft, Modifiers::ALT), Some(Message::Back));
    assert_eq!(
        named(Named::ArrowRight, Modifiers::ALT),
        Some(Message::Forward)
    );
    assert_eq!(
        named(Named::BrowserBack, Modifiers::empty()),
        Some(Message::Back)
    );
    assert_eq!(
        named(Named::BrowserForward, Modifiers::empty()),
        Some(Message::Forward)
    );
    assert_eq!(named(Named::ArrowLeft, Modifiers::empty()), None);
    assert_eq!(
        named(Named::ArrowLeft, Modifiers::ALT | Modifiers::SHIFT),
        None
    );
}

#[test]
fn undo_and_redo_shortcuts_ask_for_the_editor() {
    let undo = Some(Message::UndoKey { redo: false });
    let redo = Some(Message::UndoKey { redo: true });
    assert_eq!(latin('z', Modifiers::CTRL), undo);
    assert_eq!(latin('Z', Modifiers::CTRL | Modifiers::SHIFT), redo);
    assert_eq!(latin('y', Modifiers::CTRL), redo);
    assert_eq!(latin('z', Modifiers::empty()), None);
}

#[test]
fn control_shortcuts_manage_tabs_and_files() {
    assert_eq!(latin('o', Modifiers::CTRL), Some(Message::OpenDialog));
    assert_eq!(latin('w', Modifiers::CTRL), Some(Message::CloseActiveTab));
    assert_eq!(latin('l', Modifiers::CTRL), Some(Message::FocusAddress));
    assert_eq!(latin('r', Modifiers::CTRL), Some(Message::Reload));
    assert_eq!(named(Named::F5, Modifiers::empty()), Some(Message::Reload));
    assert_eq!(
        named(Named::Tab, Modifiers::CTRL),
        Some(Message::CycleTab { forward: true })
    );
    assert_eq!(
        named(Named::Tab, Modifiers::CTRL | Modifiers::SHIFT),
        Some(Message::CycleTab { forward: false })
    );
    assert_eq!(latin('o', Modifiers::empty()), None);
    assert_eq!(latin('x', Modifiers::CTRL), None);
}

#[test]
fn plain_tab_asks_for_address_completion() {
    let key = |forward| Some(Message::Completion(CompletionMessage::Key { forward }));
    assert_eq!(named(Named::Tab, Modifiers::empty()), key(true));
    assert_eq!(named(Named::Tab, Modifiers::SHIFT), key(false));
    assert_eq!(named(Named::Tab, Modifiers::ALT), None);
    assert_eq!(named(Named::Tab, Modifiers::LOGO), None);
}

#[test]
fn shortcuts_use_the_physical_key_on_non_latin_layouts() {
    let event = Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: Key::Character("ㄟ".into()),
        modified_key: Key::Character("ㄟ".into()),
        physical_key: Physical::Code(Code::KeyW),
        location: iced::keyboard::Location::Standard,
        modifiers: Modifiers::CTRL,
        text: None,
        repeat: false,
    });
    assert_eq!(
        to_message(event, event::Status::Ignored, window::Id::unique()),
        Some(Message::Shortcut(Box::new(Message::CloseActiveTab)))
    );
}

#[test]
fn mouse_side_buttons_and_dropped_files_become_messages() {
    let id = window::Id::unique();
    let status = event::Status::Ignored;
    let press = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
    assert_eq!(
        to_message(press(mouse::Button::Back), status, id),
        Some(Message::Shortcut(Box::new(Message::Back)))
    );
    assert_eq!(
        to_message(press(mouse::Button::Forward), status, id),
        Some(Message::Shortcut(Box::new(Message::Forward)))
    );
    assert_eq!(to_message(press(mouse::Button::Left), status, id), None);
    let path = std::path::PathBuf::from("拖進來.md");
    assert_eq!(
        to_message(
            Event::Window(window::Event::FileDropped(path.clone())),
            status,
            id
        ),
        Some(Message::FileDropped(path))
    );
    assert_eq!(
        to_message(
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            status,
            id
        ),
        Some(Message::DragEnded)
    );
}

#[test]
fn wheel_and_touch_count_as_activity_only_through_their_own_listener() {
    let id = window::Id::unique();
    let status = event::Status::Ignored;
    let wheel = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
    });
    assert_eq!(to_message(wheel.clone(), status, id), None);
    assert_eq!(
        to_activity(wheel, status, id),
        Some(Message::Session(SessionMessage::Activity))
    );
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back));
    assert_eq!(to_activity(press, status, id), None);
}

#[test]
fn ctrl_s_saves_and_escape_is_forwarded() {
    assert_eq!(latin('s', Modifiers::CTRL), Some(Message::Save));
    assert_eq!(
        latin('S', Modifiers::CTRL | Modifiers::SHIFT),
        Some(Message::Save)
    );
    assert_eq!(latin('s', Modifiers::empty()), None);
    assert_eq!(
        named(Named::Escape, Modifiers::empty()),
        Some(Message::Escape)
    );
}

#[test]
fn ctrl_comma_toggles_the_settings_even_when_an_ime_changes_the_character() {
    let open = Message::Settings(SettingsMessage::Toggle(Section::Appearance));
    assert_eq!(latin(',', Modifiers::CTRL), Some(open.clone()));
    assert_eq!(latin(',', Modifiers::empty()), None);
    let event = Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: Key::Character("，".into()),
        modified_key: Key::Character("，".into()),
        physical_key: Physical::Code(Code::Comma),
        location: iced::keyboard::Location::Standard,
        modifiers: Modifiers::CTRL,
        text: None,
        repeat: false,
    });
    assert_eq!(
        to_message(event, event::Status::Ignored, window::Id::unique()),
        Some(Message::Shortcut(Box::new(open)))
    );
}
