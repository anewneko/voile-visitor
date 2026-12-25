use iced::widget::{column, container, opaque, responsive, row, text, text_input, tooltip};
use iced::{Center, Element, Fill, Right, Shrink, Theme, border};

use super::{FindBar, FindMessage, half_input_id};
use crate::browser::Message;
use crate::browser::view::{BAR_TEXT_SIZE, hint};
use crate::i18n::find::Find;
use crate::theme::{self, Icon, IconShape, Kind};

const LABEL_WIDTH: f32 = 96.0;
const HALF_LABEL_WIDTH: f32 = 72.0;
const PANEL_WIDTH: f32 = 416.0;
const HALF_PANEL_WIDTH: f32 = 404.0;
const TWO_LINE_WIDTH: f32 = 300.0;

pub(in crate::browser) fn panel(find: &FindBar, focused: bool) -> Element<'_, Message> {
    let content = row![
        input(find, focused),
        container(label(find)).center_x(LABEL_WIDTH),
        steps(find),
    ]
    .spacing(4)
    .align_y(Center);
    opaque(framed(content).max_width(PANEL_WIDTH))
}

pub(in crate::browser) fn half_panel(find: &FindBar, focused: bool) -> Element<'_, Message> {
    let panel = responsive(move |size| {
        let panel = if size.width < TWO_LINE_WIDTH {
            let status = row![container(label(find)).width(Fill), steps(find)].align_y(Center);
            framed(column![input(find, focused), status].spacing(4))
        } else {
            let label = container(label(find)).center_x(HALF_LABEL_WIDTH);
            let content = row![input(find, focused), label, steps(find)];
            framed(content.spacing(4).align_y(Center))
        };
        container(panel.max_width(HALF_PANEL_WIDTH))
            .width(Fill)
            .align_x(Right)
            .into()
    });
    container(panel.height(Shrink)).padding([0, 12]).into()
}

fn framed<'a>(content: impl Into<Element<'a, Message>>) -> container::Container<'a, Message> {
    container(content).padding([4, 6]).style(panel_style)
}

fn input(find: &FindBar, focused: bool) -> Element<'_, Message> {
    let input = text_input(&Find::Input.to_string(), &find.query)
        .id(half_input_id(focused))
        .on_input(|query| Message::Find(FindMessage::Changed(query)))
        .on_submit(Message::Find(FindMessage::Submitted))
        .size(BAR_TEXT_SIZE)
        .padding(5)
        .width(Fill)
        .style(theme::style::input);
    theme::focus_ring(input).into()
}

fn label(find: &FindBar) -> Element<'_, Message> {
    let missing = find.total() == 0;
    let label = find
        .label()
        .map_or_else(String::new, |label| label.to_string());
    text(label)
        .size(13)
        .style(move |theme: &Theme| label_style(theme, missing))
        .into()
}

fn steps(find: &FindBar) -> Element<'_, Message> {
    let step = |forward| (find.total() > 0).then_some(FindMessage::Step { forward });
    row![
        action(Icon::ArrowUp, Find::Previous, step(false)),
        action(Icon::ArrowDown, Find::Next, step(true)),
        action(Icon::Close, Find::Close, Some(FindMessage::Close)),
    ]
    .spacing(4)
    .into()
}

fn action<'a>(icon: Icon, tip: Find, message: Option<FindMessage>) -> Element<'a, Message> {
    let button = theme::icon_button(icon, IconShape::Small, Kind::Icon)
        .on_press_maybe(message.map(Message::Find));
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

fn label_style(theme: &Theme, missing: bool) -> text::Style {
    let scheme = theme::scheme(theme);
    text::Style {
        color: Some(if missing { scheme.danger } else { scheme.text }),
    }
}

fn panel_style(theme: &Theme) -> container::Style {
    let scheme = theme::scheme(theme);
    container::Style::default()
        .background(scheme.window)
        .color(scheme.text)
        .border(border::rounded(6).color(scheme.border).width(1))
}
