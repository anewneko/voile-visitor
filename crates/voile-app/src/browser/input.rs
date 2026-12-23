use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Modifiers};
use iced::{Event, event, mouse, touch, window};

use super::Message;
use super::bookmarks::{BookmarkMessage, Pane};
use super::completion::CompletionMessage;
use super::create::CreateMessage;
use super::find::FindMessage;
use super::library::LibraryMessage;
use super::links::{LinkMessage, RelocateMessage};
use super::marking::MarkMessage;
use super::menu::MenuMessage;
use super::organize::{OrganizeMessage, Start};
use super::session::SessionMessage;
use super::settings::{Section, SettingsMessage};
use super::sidebar::SidebarMessage;
use super::split::SplitMessage;
use super::zoom;

pub(crate) fn to_message(
    event: Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::ModifiersChanged(modifiers))
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat,
            ..
        }) => zoom::key(&key, physical_key, modifiers)
            .or_else(|| shortcut(&key, latin(&key, physical_key), modifiers))
            .filter(|message| !(repeat && opens_once(message)))
            .map(pressed),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => {
            Some(pressed(Message::Back))
        }
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Forward)) => {
            Some(pressed(Message::Forward))
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::DragEnded),
        Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
        Event::Window(window::Event::Moved(at)) => {
            Some(Message::Session(SessionMessage::WindowMoved(at)))
        }
        Event::Window(window::Event::Resized(size)) => {
            Some(Message::Session(SessionMessage::WindowResized(size)))
        }
        _ => None,
    }
}

fn opens_once(message: &Message) -> bool {
    matches!(
        message,
        Message::Menu(MenuMessage::Key)
            | Message::Organize(OrganizeMessage::ContextKey)
            | Message::Create(CreateMessage::Choose)
            | Message::Sidebar(SidebarMessage::DeleteKey)
    )
}

fn pressed(message: Message) -> Message {
    Message::Shortcut(Box::new(message))
}

fn latin(key: &Key, physical_key: Physical) -> Option<char> {
    key.to_latin(physical_key).or(match physical_key {
        Physical::Code(Code::Comma) => Some(','),
        Physical::Code(Code::Backslash) => Some('\\'),
        _ => None,
    })
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "iced::event::listen_with 要求以值接收事件"
)]
pub(crate) fn to_activity(
    event: Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::WheelScrolled { .. })
        | Event::Touch(touch::Event::FingerLifted { .. }) => {
            Some(Message::Session(SessionMessage::Activity))
        }
        _ => None,
    }
}

pub(crate) fn shortcut(key: &Key, latin: Option<char>, modifiers: Modifiers) -> Option<Message> {
    let alt_only = modifiers.alt() && !modifiers.command() && !modifiers.shift();
    match key {
        Key::Named(Named::ArrowLeft) if alt_only => return Some(Message::Back),
        Key::Named(Named::ArrowRight) if alt_only => return Some(Message::Forward),
        Key::Named(Named::BrowserBack) => return Some(Message::Back),
        Key::Named(Named::BrowserForward) => return Some(Message::Forward),
        Key::Named(Named::F5) => return Some(Message::Reload),
        Key::Named(Named::F1) => {
            return Some(Message::Settings(SettingsMessage::Toggle(Section::About)));
        }
        Key::Named(Named::F3) if !modifiers.command() && !modifiers.alt() => {
            return Some(Message::Find(FindMessage::Step {
                forward: !modifiers.shift(),
            }));
        }
        Key::Named(Named::F6) if modifiers.is_empty() => {
            return Some(Message::Split(SplitMessage::Switch));
        }
        Key::Named(Named::F10) if modifiers.is_empty() => {
            return Some(Message::Menu(MenuMessage::Key));
        }
        Key::Named(Named::F10) if modifiers == Modifiers::SHIFT => {
            return Some(Message::Organize(OrganizeMessage::ContextKey));
        }
        Key::Named(Named::ContextMenu) if modifiers.is_empty() => {
            return Some(Message::Organize(OrganizeMessage::ContextKey));
        }
        Key::Named(Named::F2) => {
            return Some(Message::Links(LinkMessage::Relocate(
                RelocateMessage::Start,
            )));
        }
        Key::Named(Named::Delete) if modifiers.is_empty() => {
            return Some(Message::Sidebar(SidebarMessage::DeleteKey));
        }
        Key::Named(Named::Escape) => return Some(Message::Escape),
        Key::Named(Named::Tab) if modifiers.command() => {
            return Some(Message::CycleTab {
                forward: !modifiers.shift(),
            });
        }
        Key::Named(Named::Tab) if (modifiers - Modifiers::SHIFT).is_empty() => {
            return Some(Message::Completion(CompletionMessage::Key {
                forward: !modifiers.shift(),
            }));
        }
        _ => {}
    }
    if !modifiers.command() || modifiers.alt() {
        return None;
    }
    match latin? {
        'o' | 'O' if modifiers.shift() => {
            Some(Message::Bookmarks(BookmarkMessage::Open(Pane::Bookmarks)))
        }
        'o' | 'O' => Some(Message::OpenDialog),
        'p' | 'P' if modifiers.shift() => Some(Message::Mark(MarkMessage::PrivateKey)),
        'n' | 'N' if !modifiers.shift() => Some(Message::Create(CreateMessage::Choose)),
        't' | 'T' => Some(Message::NewTab),
        'w' | 'W' => Some(Message::CloseActiveTab),
        'l' | 'L' if modifiers.shift() => Some(Message::Library(LibraryMessage::Open)),
        'l' | 'L' => Some(Message::FocusAddress),
        'r' | 'R' => Some(Message::Reload),
        's' | 'S' => Some(Message::Save),
        'e' | 'E' => Some(Message::ToggleLock),
        'b' | 'B' => Some(Message::Sidebar(SidebarMessage::Toggle)),
        'f' | 'F' if !modifiers.shift() => Some(Message::Find(FindMessage::Open)),
        'd' | 'D' => Some(Message::Bookmarks(BookmarkMessage::Toggle)),
        'h' | 'H' => Some(Message::Bookmarks(BookmarkMessage::Open(Pane::Visits))),
        'c' | 'C' if !modifiers.shift() => Some(Message::CopyKey),
        'a' | 'A' if !modifiers.shift() => Some(Message::SelectAllKey),
        'z' | 'Z' => Some(Message::UndoKey {
            redo: modifiers.shift(),
        }),
        'y' | 'Y' => Some(Message::UndoKey { redo: true }),
        'm' | 'M' if modifiers.shift() => {
            Some(Message::Organize(OrganizeMessage::Start(Start::Move {
                block: None,
                section: false,
            })))
        }
        '\\' => Some(Message::Split(SplitMessage::Toggle)),
        ',' => Some(Message::Settings(SettingsMessage::Toggle(
            Section::Appearance,
        ))),
        _ => None,
    }
}
