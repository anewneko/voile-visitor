use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{self, Binding, KeyPress, Status, TextEditor};
use iced::widget::{container, scrollable};
use iced::{Border, Color, Element, Fill, Theme};
use voile_core::document::Document;

use super::sheet::Sheet;
use super::{Whole, face};
use crate::editor::view::{bindings, style};
use crate::editor::{Message, PADDING_Y};
use crate::render::{self, CODE_SIZE, LINE_HEIGHT, MAX_WIDTH, Page, Zoom};

pub(in crate::editor) fn view<'a>(
    whole: &'a Whole,
    start: usize,
    document: &'a Document,
    page: &'a Page,
    zoom: Zoom,
    id: &'static str,
) -> Element<'a, Message> {
    let editor = TextEditor::new(&whole.content)
        .id(id)
        .on_action(Message::Action)
        .font(render::mono_font())
        .size(zoom.scale(CODE_SIZE))
        .line_height(LINE_HEIGHT)
        .wrapping(Wrapping::WordOrGlyph)
        .padding([PADDING_Y, 0.0])
        .key_binding(keys)
        .style(bare)
        .highlight_with((), face::format);
    let sheet = Sheet {
        editor,
        document,
        page,
        start,
        cursor: whole.content.cursor().position,
        caret: &whole.caret,
    };
    let body = container(Element::from(sheet))
        .padding(render::page_padding(zoom))
        .max_width(zoom.scale(MAX_WIDTH));
    scrollable(container(body).center_x(Fill))
        .id(page.scroll_id().clone())
        .width(Fill)
        .height(Fill)
        .into()
}

fn keys(key: KeyPress) -> Option<Binding<Message>> {
    let focused = matches!(key.status, Status::Focused { .. });
    let plain = focused && !key.modifiers.command() && !key.modifiers.alt();
    let select = key.modifiers.shift();
    match key.key {
        Key::Named(Named::Escape) => None,
        Key::Named(Named::PageUp) if plain => Some(Binding::Custom(Message::PageKey {
            down: false,
            select,
        })),
        Key::Named(Named::PageDown) if plain => {
            Some(Binding::Custom(Message::PageKey { down: true, select }))
        }
        _ => bindings(key),
    }
}

fn bare(theme: &Theme, status: Status) -> text_editor::Style {
    text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        ..style(theme, status)
    }
}
