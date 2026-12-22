use iced::keyboard::{self, Modifiers, key::Named};
use voile_core::markup::{Marker, Style};

use super::state::Action;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Key {
    Action(Action),
    Vertical { down: bool, select: bool },
    Home { select: bool },
    End { select: bool },
    Copy { cut: bool },
    Paste,
}

pub(crate) fn key(event: &keyboard::Event) -> Option<Key> {
    let keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        text,
        ..
    } = event
    else {
        return None;
    };
    let select = modifiers.shift();
    let word = modifiers.command();
    if let keyboard::Key::Named(named) = key.as_ref() {
        return named_key(named, select, word);
    }
    if modifiers.command() {
        return shortcut(key.to_latin(*physical_key)?, *modifiers);
    }
    let text = text.as_ref()?;
    if text.chars().any(char::is_control) || modifiers.alt() {
        return None;
    }
    Some(Key::Action(Action::Insert(text.to_string())))
}

fn named_key(named: Named, select: bool, word: bool) -> Option<Key> {
    Some(match named {
        Named::ArrowLeft => Key::Action(Action::Left { select, word }),
        Named::ArrowRight => Key::Action(Action::Right { select, word }),
        Named::ArrowUp => Key::Vertical {
            down: false,
            select,
        },
        Named::ArrowDown => Key::Vertical { down: true, select },
        Named::Home => Key::Home { select },
        Named::End => Key::End { select },
        Named::Backspace if word => Key::Action(Action::DeleteWord { backward: true }),
        Named::Delete if word => Key::Action(Action::DeleteWord { backward: false }),
        Named::Backspace => Key::Action(Action::Backspace),
        Named::Delete => Key::Action(Action::Delete),
        Named::Escape => Key::Action(Action::Escape),
        Named::Tab if !word => Key::Action(Action::Indent { outdent: select }),
        Named::Enter => Key::Action(Action::Insert("\n".to_owned())),
        Named::Space => Key::Action(Action::Insert(" ".to_owned())),
        _ => return None,
    })
}

fn shortcut(latin: char, modifiers: Modifiers) -> Option<Key> {
    Some(match (latin.to_ascii_lowercase(), modifiers.shift()) {
        ('a', _) => Key::Action(Action::SelectAll),
        ('c', _) => Key::Copy { cut: false },
        ('x', _) => Key::Copy { cut: true },
        ('v', _) => Key::Paste,
        ('b', false) => Key::Action(Action::Format(Marker::Style(Style::Strong))),
        ('i', false) => Key::Action(Action::Format(Marker::Style(Style::Emphasis))),
        _ => return None,
    })
}
