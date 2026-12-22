use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, row, scrollable, text, tooltip};
use iced::{Center, Element, Fill, Shrink, padding};
use voile_core::document::{Document, LineEnding};

use super::tab::Tab;
use super::view::{faded_text, hint};
use super::{Browser, Message};
use crate::render;
use crate::theme;

const TAB_WIDTH: f32 = 200.0;
const PATH_SIZE: f32 = 12.0;
const STATUS_SIZE: f32 = 13.0;
const BOM: char = '\u{feff}';

pub(crate) fn format_label(document: &Document) -> String {
    let encoding = if document.source().starts_with(BOM) {
        "UTF-8 BOM"
    } else {
        "UTF-8"
    };
    let ending = match document.line_ending() {
        LineEnding::Lf => "LF",
        LineEnding::CrLf => "CRLF",
    };
    format!("Markdown · {encoding} · {ending}")
}

impl Browser {
    pub(super) fn tab_bar(&self) -> Element<'_, Message> {
        let tabs = self.tabs.iter().map(|tab| self.tab_view(tab));
        let add = button(text("+").size(16))
            .on_press(Message::NewTab)
            .padding([2, 10])
            .style(theme::style::text_button);
        let tabs = scrollable(row(tabs).spacing(2))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(3).scroller_width(3),
            ))
            .width(Shrink);
        let bar = row![
            tabs,
            tooltip(add, hint("新分頁（Ctrl+T）"), tooltip::Position::Bottom),
        ]
        .spacing(2)
        .align_y(Center);
        container(bar)
            .padding([4, 6])
            .width(Fill)
            .style(theme::style::window)
            .into()
    }

    fn tab_view<'a>(&self, tab: &'a Tab) -> Element<'a, Message> {
        let active = self.active == Some(tab.id);
        let label = text(self.marked_label(tab))
            .size(13)
            .wrapping(Wrapping::None);
        let close = button(text("×").size(14))
            .on_press(Message::CloseTab(tab.id))
            .padding([0, 4])
            .style(theme::style::text_button);
        let body = row![container(label).width(Fill).clip(true), close]
            .spacing(4)
            .align_y(Center);
        let accent = container(column![])
            .width(Fill)
            .height(2)
            .style(move |theme| theme::style::accent(theme, active));
        let styled = container(column![accent, container(body).padding([4, 8])])
            .width(TAB_WIDTH)
            .style(move |theme| theme::style::tab(theme, active));
        let area = mouse_area(styled)
            .on_press(Message::TabPressed(tab.id))
            .on_middle_press(Message::CloseTab(tab.id))
            .on_enter(Message::TabHovered(tab.id));
        tooltip(area, hint(tab.location()), tooltip::Position::Bottom).into()
    }

    pub(super) fn path_bar(&self) -> Option<Element<'_, Message>> {
        let tab = self.active_document()?;
        let path = text(tab.path().display().to_string())
            .size(PATH_SIZE)
            .font(render::mono_font())
            .wrapping(Wrapping::WordOrGlyph)
            .style(faded_text);
        let line = container(column![])
            .width(Fill)
            .height(1)
            .style(theme::style::divider);
        Some(
            container(column![path, line].spacing(8))
                .padding(padding::top(10).left(24).right(24))
                .width(Fill)
                .into(),
        )
    }

    pub(super) fn status_bar(&self) -> Element<'_, Message> {
        let message = self.status.as_deref().unwrap_or("");
        let format = self
            .active_document()
            .and_then(|tab| tab.content.loaded())
            .map_or_else(String::new, |loaded| format_label(&loaded.document));
        let mut bar = row![
            container(
                text(message)
                    .size(STATUS_SIZE)
                    .wrapping(Wrapping::WordOrGlyph)
            )
            .width(Fill),
        ]
        .spacing(16);
        if let Some(zoom) = self.zoom_indicator() {
            bar = bar.push(zoom);
        }
        let bar = bar.push(
            text(format)
                .size(STATUS_SIZE)
                .font(render::mono_font())
                .style(faded_text)
                .width(Shrink),
        );
        let line = container(column![])
            .width(Fill)
            .height(1)
            .style(theme::style::divider);
        column![line, container(bar).padding([4, 12]).width(Fill)].into()
    }
}
