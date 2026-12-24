use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable;
use iced::widget::{center, column, container, mouse_area, opaque, row, text, tooltip};
use iced::{Center, Element, Fill, Length, Shrink, Task};
use voile_core::library::LibraryEntry;

use super::bookmarks::BookmarkMessage;
use super::create::{CreateForm, create_view};
use super::delete::{DeleteForm, delete_view};
use super::library::{LibraryMessage, remove_view};
use super::links::{RepairForm, repair_view};
use super::menu::MenuMessage;
use super::organize::OrganizeMessage;
use super::rename::{RenameForm, rename_view};
use super::settings::{Settings, SettingsMessage};
use super::sidebar::SidebarMessage;
use super::tab::TabId;
use super::update::unless_editor_focused;
use super::view::hint;
use super::{Browser, Message};
use crate::i18n::sidebar::Tree;
use crate::i18n::window::Bar;
use crate::theme::{self, Icon, IconShape, Kind};

const MEDIUM_WIDTH: f32 = 720.0;
const LARGE_WIDTH: f32 = 960.0;
const LARGE_HEIGHT: f32 = 720.0;
const TITLE_SIZE: f32 = 15.0;
const BORDER_WIDTH: f32 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Dialog {
    Settings(Settings),
    Library,
    RemoveLibrary(LibraryEntry),
    Search,
    Bookmarks,
    Outline,
    Organize(Box<super::organize::Organize>),
    CloseTabs(Vec<TabId>),
    Create(CreateForm),
    Rename(RenameForm),
    Delete(DeleteForm),
    Repair(Box<RepairForm>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialogSize {
    Medium,
    Large,
}

impl Browser {
    pub(super) fn show_dialog(&mut self, dialog: Dialog) -> Task<Message> {
        self.menu = false;
        let was_open = self.dialog.is_some();
        self.dialog = Some(dialog);
        if was_open {
            Task::none()
        } else {
            operate(focusable::unfocus())
        }
    }

    pub(super) fn shortcut(&mut self, message: Message) -> Task<Message> {
        let toggles_dialog = matches!(
            message,
            Message::Escape
                | Message::Settings(SettingsMessage::Toggle(_))
                | Message::Bookmarks(BookmarkMessage::Open(_))
                | Message::Library(LibraryMessage::Open)
        );
        if self.dialog.is_some() && !toggles_dialog {
            return Task::none();
        }
        if let Some(task) = self.tree_key(&message) {
            return task;
        }
        let typing = matches!(
            message,
            Message::CopyKey | Message::SelectAllKey | Message::UndoKey { .. } | Message::Zoom(_)
        );
        if matches!(message, Message::Completion(_)) || (typing && self.tagging.is_open()) {
            return self.dispatch(message);
        }
        let closes_own_menu = match message {
            Message::Menu(MenuMessage::Key) => self.menu,
            Message::Organize(OrganizeMessage::ContextKey) => self.organizer.context_open(),
            _ => false,
        };
        if !matches!(message, Message::Escape) {
            self.completion.close();
            self.close_menus();
        }
        if closes_own_menu {
            return Task::none();
        }
        if matches!(message, Message::Sidebar(SidebarMessage::Toggle)) && self.editing_inline() {
            return unless_editor_focused(move || Task::done(message.clone()));
        }
        self.dispatch(message)
    }

    fn editing_inline(&self) -> bool {
        self.active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.editor.is_inline())
    }

    pub(super) fn close_dialog(&mut self) -> Task<Message> {
        self.dialog = None;
        Task::none()
    }

    pub(super) fn is_showing(&self, dialog: &Dialog) -> bool {
        self.dialog.as_ref() == Some(dialog)
    }

    pub(super) fn dialog_view(&self) -> Option<Element<'_, Message>> {
        Some(match self.dialog.as_ref()? {
            Dialog::Settings(settings) => self.settings_view(settings),
            Dialog::Library => frame(Tree::Title, self.library_page(), DialogSize::Medium),
            Dialog::RemoveLibrary(library) => remove_view(library),
            Dialog::Search => {
                let page = self.search_page();
                frame(page.title(), self.search_view(page), DialogSize::Large)
            }
            Dialog::Bookmarks => frame(
                self.bookmarks.pane.title(),
                self.bookmark_page(),
                DialogSize::Large,
            ),
            Dialog::Outline => {
                let page = self.outline.as_ref()?;
                frame(page.title(), Self::outline_view(page), DialogSize::Large)
            }
            Dialog::Organize(organize) => Self::organize_view(organize),
            Dialog::CloseTabs(closing) => self.close_tabs_view(closing),
            Dialog::Create(form) => create_view(form),
            Dialog::Rename(form) => rename_view(form),
            Dialog::Delete(form) => delete_view(form),
            Dialog::Repair(form) => repair_view(form),
        })
    }
}

pub(crate) fn frame<'a>(
    title: impl text::IntoFragment<'a>,
    body: impl Into<Element<'a, Message>>,
    size: DialogSize,
) -> Element<'a, Message> {
    let close = theme::icon_button(Icon::Close, IconShape::Small, Kind::Icon)
        .on_press(Message::CloseDialog);
    let close = tooltip(close, hint(Bar::CloseDialog), tooltip::Position::Bottom);
    let header = row![text(title).size(TITLE_SIZE).width(Fill), close].align_y(Center);
    let divider = container(column![])
        .width(Fill)
        .height(1)
        .style(theme::style::divider);
    let (width, height, max_height): (f32, Length, f32) = match size {
        DialogSize::Medium => (MEDIUM_WIDTH, Shrink, f32::INFINITY),
        DialogSize::Large => (LARGE_WIDTH, Fill, LARGE_HEIGHT),
    };
    let card = container(
        column![
            container(header).padding([12, 24]),
            divider,
            container(body).height(height)
        ]
        .width(Fill)
        .height(height),
    )
    .padding(BORDER_WIDTH)
    .max_width(width)
    .max_height(max_height)
    .height(height)
    .style(theme::style::dialog);
    let backdrop = mouse_area(
        center(opaque(card))
            .padding(32)
            .style(theme::style::backdrop),
    )
    .on_press(Message::CloseDialog);
    opaque(backdrop)
}

#[cfg(test)]
mod tests {
    use iced::widget::{scrollable, text, text_input};
    use iced::{Event, Point, Settings, mouse};
    use iced_test::simulator::Simulator;

    use super::{DialogSize, frame};
    use crate::browser::Message;
    use crate::render::{DEFAULT_FONT, bundled_fonts};
    use crate::theme::Icon;

    fn settings() -> Settings {
        Settings {
            default_font: DEFAULT_FONT,
            fonts: bundled_fonts(),
            ..Settings::default()
        }
    }

    #[test]
    fn both_sizes_hold_inputs_and_long_scrolling_content() {
        for size in [DialogSize::Medium, DialogSize::Large] {
            let lines = (0..80).map(|index| text(format!("第 {index} 行")).into());
            let body = iced::widget::column![
                text_input("輸入", "").on_input(|_| Message::CloseDialog),
                scrollable(iced::widget::Column::with_children(lines)).height(300),
            ];
            let mut ui =
                Simulator::with_size(settings(), (1000.0, 700.0), frame("標題", body, size));
            assert!(ui.find("標題").is_ok());
            assert!(ui.find("第 0 行").is_ok());
            let _ = ui.click(Icon::Close.id()).expect("找得到關閉鈕");
            let messages: Vec<Message> = ui.into_messages().collect();
            assert_eq!(messages, [Message::CloseDialog]);
        }
    }

    #[test]
    fn clicks_inside_the_card_do_not_close_it() {
        let mut ui = Simulator::with_size(
            settings(),
            (1000.0, 700.0),
            frame("標題", text("內容"), DialogSize::Medium),
        );
        let inside = ui.find("內容").expect("找得到內容").bounds().center();
        let at = Point::new(inside.x, inside.y);
        ui.point_at(at);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);
        assert_eq!(ui.into_messages().count(), 0);
    }
}
