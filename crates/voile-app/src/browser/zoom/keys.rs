use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Key, Modifiers};

use super::ZoomMessage;
use crate::browser::Message;

pub(in crate::browser) fn key(
    key: &Key,
    physical: Physical,
    modifiers: Modifiers,
) -> Option<Message> {
    if !modifiers.command() || modifiers.alt() {
        return None;
    }
    let zoom = match symbol(key, physical)? {
        '=' | '+' => ZoomMessage::Larger,
        '-' | '_' => ZoomMessage::Smaller,
        '0' => ZoomMessage::Reset,
        _ => return None,
    };
    Some(Message::Zoom(zoom))
}

fn symbol(key: &Key, physical: Physical) -> Option<char> {
    let Key::Character(text) = key else {
        return None;
    };
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) if only < '\u{370}' => Some(only),
        _ => by_position(physical),
    }
}

fn by_position(physical: Physical) -> Option<char> {
    let Physical::Code(code) = physical else {
        return None;
    };
    match code {
        Code::Equal => Some('='),
        Code::NumpadAdd => Some('+'),
        Code::Minus | Code::NumpadSubtract => Some('-'),
        Code::Digit0 | Code::Numpad0 => Some('0'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::{Code, Physical};
    use iced::keyboard::{Key, Modifiers};

    use super::key;
    use crate::browser::Message;
    use crate::browser::zoom::ZoomMessage;

    fn press(text: &str, code: Code, modifiers: Modifiers) -> Option<Message> {
        key(
            &Key::Character(text.into()),
            Physical::Code(code),
            modifiers,
        )
    }

    fn zoom(message: ZoomMessage) -> Message {
        Message::Zoom(message)
    }

    #[test]
    fn ctrl_with_plus_minus_and_zero_zoom_the_reading_area() {
        let ctrl = Modifiers::CTRL;
        let shifted = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(
            press("=", Code::Equal, ctrl),
            Some(zoom(ZoomMessage::Larger))
        );
        assert_eq!(
            press("+", Code::Equal, shifted),
            Some(zoom(ZoomMessage::Larger))
        );
        assert_eq!(
            press("+", Code::NumpadAdd, ctrl),
            Some(zoom(ZoomMessage::Larger))
        );
        assert_eq!(
            press("-", Code::Minus, ctrl),
            Some(zoom(ZoomMessage::Smaller))
        );
        assert_eq!(
            press("-", Code::NumpadSubtract, ctrl),
            Some(zoom(ZoomMessage::Smaller))
        );
        assert_eq!(
            press("0", Code::Digit0, ctrl),
            Some(zoom(ZoomMessage::Reset))
        );
        assert_eq!(
            press("0", Code::Numpad0, ctrl),
            Some(zoom(ZoomMessage::Reset))
        );
    }

    #[test]
    fn falls_back_to_the_key_position_when_an_input_method_changes_the_character() {
        let ctrl = Modifiers::CTRL;
        assert_eq!(
            press("ㄦ", Code::Minus, ctrl),
            Some(zoom(ZoomMessage::Smaller))
        );
        assert_eq!(
            press("ㄢ", Code::Digit0, ctrl),
            Some(zoom(ZoomMessage::Reset))
        );
        assert_eq!(press("ㄧ", Code::KeyU, ctrl), None);
    }

    #[test]
    fn needs_ctrl_without_alt() {
        assert_eq!(press("=", Code::Equal, Modifiers::empty()), None);
        assert_eq!(press("-", Code::Minus, Modifiers::SHIFT), None);
        assert_eq!(
            press("0", Code::Digit0, Modifiers::CTRL | Modifiers::ALT),
            None
        );
        assert_eq!(press("a", Code::KeyA, Modifiers::CTRL), None);
    }
}
