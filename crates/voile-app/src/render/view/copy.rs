use iced::widget::{container, hover, tooltip};
use iced::{Element, Fill, Right};

use super::Look;
use super::style::{CODE_LINE_HEIGHT, CODE_SIZE};
use crate::i18n::menu as words;
use crate::render::Message;
use crate::render::select::{PieceKey, copy_button_id};
use crate::theme::{self, Icon, IconShape, Kind};

pub(super) const CODE_PADDING: [f32; 2] = [12.0, 16.0];
const INSET: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 24.0;
const MINI_HEIGHT: f32 = 20.0;

pub(super) fn with_button<'a>(block: Element<'a, Message>, look: Look<'a>) -> Element<'a, Message> {
    let key = look.key();
    hover(block, overlay(key, look.copied == Some(&key), look))
}

fn overlay<'a>(key: PieceKey, copied: bool, look: Look<'_>) -> Element<'a, Message> {
    let shortest = 2.0 * look.px(CODE_PADDING[0]) + look.px(CODE_SIZE) * CODE_LINE_HEIGHT;
    let (shape, height) = if shortest < BUTTON_HEIGHT + INSET {
        (IconShape::Mini, MINI_HEIGHT)
    } else {
        (IconShape::Small, BUTTON_HEIGHT)
    };
    let inset = ((shortest - height) / 2.0).clamp(0.0, INSET);
    let icon = if copied { Icon::Check } else { Icon::Copy };
    let button = theme::icon_button(icon, shape, Kind::Secondary).on_press(Message::CopyCode(key));
    let target = container(button).id(copy_button_id());
    let tipped = tooltip(
        target,
        theme::hint(words::TextMenu::Copy),
        tooltip::Position::Bottom,
    );
    container(tipped)
        .width(Fill)
        .align_x(Right)
        .padding([inset, INSET])
        .into()
}
