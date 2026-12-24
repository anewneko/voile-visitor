use iced::widget::text::Wrapping;
use iced::widget::{Column, column, container, row, scrollable, space, text, text_input};
use iced::{Center, Element, Fill, Shrink};

use super::TagMessage;
use super::offer::{Offer, Offered};
use super::picker::{Choice, LIST_HEIGHT, Picker, ROW_HEIGHT, input_id, list_id};
use crate::browser::Message;
use crate::browser::view::faded_text;
use crate::i18n::Quoted;
use crate::i18n::tagging::Picker as Words;
use crate::theme::{self, ICON_SIZE, Icon, Kind, Shape, glyph};

const WIDTH: f32 = 260.0;
const PADDING: f32 = 8.0;
const INPUT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;
const SCROLLBAR_GAP: f32 = 2.0;

fn tagging(message: TagMessage) -> Message {
    Message::Tagging(message)
}

pub(super) fn panel(picker: &Picker, offer: Offer) -> Element<'_, Message> {
    let input = text_input(&Words::Input.to_string(), &picker.input)
        .id(input_id())
        .on_input(|text| tagging(TagMessage::Input(text)))
        .size(INPUT_SIZE)
        .padding([5, 8])
        .style(theme::style::input);
    let body = column![theme::focus_ring(input)].spacing(PADDING);
    if offer.rows.is_empty() && offer.fresh.is_empty() {
        return framed(body.push(note()));
    }
    let mut choices = column![];
    if !offer.fresh.is_empty() {
        choices = choices.push(fresh(
            &offer.fresh,
            Kind::row(picker.is_chosen(&Choice::Typed)),
        ));
    }
    if !offer.rows.is_empty() {
        let rows = offer.rows.into_iter().map(|row| offered(picker, row));
        let list = scrollable(Column::with_children(rows).width(Fill))
            .id(list_id())
            .on_scroll(|viewport| tagging(TagMessage::Scrolled(viewport.absolute_offset().y)))
            .spacing(SCROLLBAR_GAP)
            .height(Shrink);
        choices = choices.push(container(list).max_height(LIST_HEIGHT));
    }
    framed(body.push(choices))
}

fn framed(body: Column<'_, Message>) -> Element<'_, Message> {
    container(body)
        .width(WIDTH)
        .padding(PADDING)
        .style(theme::style::menu)
        .into()
}

fn fresh<'a>(tags: &[String], kind: Kind) -> Element<'a, Message> {
    let added = Words::AddTyped {
        tags: Quoted(tags.to_vec()),
    };
    let label = theme::label(added, Shape::Menu)
        .wrapping(Wrapping::WordOrGlyph)
        .width(Fill);
    let content = row![glyph(Icon::Plus), label]
        .spacing(Shape::Menu.gap())
        .align_y(Center);
    theme::shaped(content, Shape::Menu, kind)
        .on_press(tagging(TagMessage::Pick(Choice::Typed)))
        .width(Fill)
        .into()
}

fn offered<'a>(picker: &Picker, tag: Offered) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if tag.held {
        glyph(Icon::Check).into()
    } else {
        space().width(ICON_SIZE).into()
    };
    let choice = Choice::Tag(tag.name.clone());
    let kind = Kind::row(picker.is_chosen(&choice));
    let name = theme::label(tag.name, Shape::Menu).wrapping(Wrapping::None);
    let mut content = row![mark, container(name).width(Fill).clip(true)]
        .spacing(Shape::Menu.gap())
        .align_y(Center);
    if let Some(documents) = tag.documents {
        content = content.push(text(documents).size(NOTE_SIZE).style(faded_text));
    }
    theme::shaped(content, Shape::Menu, kind)
        .on_press(tagging(TagMessage::Pick(choice)))
        .width(Fill)
        .height(ROW_HEIGHT)
        .into()
}

fn note<'a>() -> Element<'a, Message> {
    container(
        text(Words::Empty)
            .size(NOTE_SIZE)
            .wrapping(Wrapping::WordOrGlyph)
            .style(faded_text),
    )
    .padding([4, 8])
    .into()
}
