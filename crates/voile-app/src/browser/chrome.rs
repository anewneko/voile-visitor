use iced::widget::text::Wrapping;
use iced::widget::{column, container, mouse_area, row, scrollable, text, tooltip};
use iced::{Center, Element, Fill, Shrink};
use voile_core::document::{Document, LineEnding};

use super::tab::Tab;
use super::tab_menu::TabMenuMessage;
use super::view::{faded_text, hint};
use super::{Browser, Message};
use crate::i18n::window::Bar;
use crate::render;
use crate::theme::{self, Icon, IconShape, Kind};

const TAB_WIDTH: f32 = 200.0;
const TAB_PADDING: f32 = 4.0;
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
        let add =
            theme::icon_button(Icon::Plus, IconShape::Small, Kind::Icon).on_press(Message::NewTab);
        let tabs = scrollable(row(tabs).spacing(2))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(3).scroller_width(3),
            ))
            .width(Shrink);
        let bar = row![
            tabs,
            tooltip(add, hint(Bar::NewTabTip), tooltip::Position::Bottom),
        ]
        .spacing(2)
        .align_y(Center);
        let bar = container(bar)
            .padding([4, 6])
            .width(Fill)
            .style(theme::style::window);
        self.with_tab_menu(bar.into())
    }

    fn tab_view<'a>(&self, tab: &'a Tab) -> Element<'a, Message> {
        let active = self.active == Some(tab.id);
        let shown = self.is_shown(tab.id);
        let close = theme::icon_button(Icon::Close, IconShape::Mini, Kind::Icon)
            .on_press(Message::CloseTab(tab.id));
        let label = tooltip(
            self.label_view(tab, shown),
            hint(tab.location()),
            tooltip::Position::Bottom,
        )
        .gap(TAB_PADDING);
        let close = tooltip(close, hint(Bar::CloseTab), tooltip::Position::Bottom).gap(TAB_PADDING);
        let body = row![label, close].spacing(4).align_y(Center);
        let accent = container(column![])
            .width(Fill)
            .height(2)
            .style(move |theme| {
                if shown && !active {
                    theme::style::faint_accent(theme)
                } else {
                    theme::style::accent(theme, active)
                }
            });
        let styled = container(column![accent, container(body).padding([TAB_PADDING, 8.0])])
            .width(TAB_WIDTH)
            .style(move |theme| theme::style::tab(theme, shown));
        mouse_area(styled)
            .on_press(Message::TabPressed(tab.id))
            .on_middle_press(Message::CloseTab(tab.id))
            .on_right_press(Message::TabMenu(TabMenuMessage::Open(tab.id)))
            .on_enter(Message::TabHovered(tab.id))
            .into()
    }

    pub(super) fn status_bar(&self) -> Element<'_, Message> {
        let message = self
            .status
            .as_ref()
            .map_or_else(String::new, ToString::to_string);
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
            .padding([4, 0])
            .width(Fill),
        ]
        .spacing(16)
        .align_y(Center);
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
        column![line, container(bar).padding([0, 12]).width(Fill)].into()
    }
}
