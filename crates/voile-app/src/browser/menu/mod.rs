mod keys;
mod list;
mod popup;

#[cfg(test)]
mod tests;

use iced::widget::tooltip;
use iced::{Element, Task};

use super::bookmarks::{BookmarkMessage, Pane};
use super::library::LibraryMessage;
use super::links::{LinkMessage, RelocateMessage};
use super::search::SearchMessage;
use super::settings::{Section, SettingsMessage};
use super::split::SplitMessage;
use super::view::hint;
use super::{Browser, Message};
use crate::i18n::menu::More;
use crate::theme::{self, Icon, IconShape, Kind};
use keys::{Step, target};
use list::{actions, panel};
use popup::popup;

pub(crate) use list::Entry;
pub(crate) use popup::{Composition, Placement, place};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MenuMessage {
    Open,
    Key,
    Highlight(usize),
    Close,
    Pick(Box<Message>),
}

fn pick(message: Message) -> Message {
    Message::Menu(MenuMessage::Pick(Box::new(message)))
}

pub(super) fn first(entries: &[Entry<Message>]) -> Option<usize> {
    target(&actions(entries), None, Step::First)
}

impl Browser {
    pub(super) fn menu(&mut self, message: MenuMessage) -> Task<Message> {
        match message {
            MenuMessage::Open => {
                self.menu = true;
                self.highlight = None;
                Task::none()
            }
            MenuMessage::Key => {
                if !self.is_asking() {
                    self.menu = true;
                    self.highlight = first(&self.menu_entries());
                }
                Task::none()
            }
            MenuMessage::Highlight(index) => {
                self.highlight = Some(index);
                Task::none()
            }
            MenuMessage::Close => {
                self.menu = false;
                Task::none()
            }
            MenuMessage::Pick(message) => {
                self.menu = false;
                self.dispatch(*message)
            }
        }
    }

    pub(super) fn close_menus(&mut self) {
        self.menu = false;
        self.organizer.close_context();
        self.tab_menu.close();
        self.sidebar.menu.close();
        self.tagging.close();
    }

    pub(super) fn is_asking(&self) -> bool {
        self.active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.prompt.is_some())
    }

    pub(super) fn with_menu<'a>(
        &self,
        anchor: impl Into<Element<'a, Message>>,
        entries: Option<Vec<Entry<Message>>>,
        placement: Placement,
        on_dismiss: Message,
    ) -> Element<'a, Message> {
        let panel = entries.map(|entries| {
            panel(entries, self.highlight, |index| {
                Message::Menu(MenuMessage::Highlight(index))
            })
        });
        popup(anchor, panel, placement, on_dismiss).into()
    }

    pub(super) fn more_button(&self) -> Element<'_, Message> {
        let more = theme::icon_button(
            Icon::More,
            IconShape::Medium,
            if self.menu {
                Kind::Selected
            } else {
                Kind::Icon
            },
        )
        .on_press(Message::Menu(MenuMessage::Open));
        let anchor = tooltip(more, hint(More::Tip), tooltip::Position::Bottom);
        self.with_menu(
            anchor,
            self.menu.then(|| self.menu_entries()),
            Placement::BelowEnd,
            Message::Menu(MenuMessage::Close),
        )
    }

    fn menu_entries(&self) -> Vec<Entry<Message>> {
        let can_save = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.editor.is_modified() && loaded.prompt.is_none());
        let document = self.active_document().is_some();
        vec![
            Entry::item(More::Open, Some("Ctrl+O"), Some(pick(Message::OpenDialog)))
                .with_icon(Icon::OpenFile),
            Entry::item(
                More::Save,
                Some("Ctrl+S"),
                can_save.then(|| pick(Message::Save)),
            )
            .with_icon(Icon::Save),
            Entry::item(
                More::Reload,
                Some("F5"),
                document.then(|| pick(Message::Reload)),
            )
            .with_icon(Icon::Reload),
            Entry::item(
                More::Relocate,
                Some("F2"),
                self.can_move().then(|| {
                    pick(Message::Links(LinkMessage::Relocate(
                        RelocateMessage::Start,
                    )))
                }),
            )
            .with_icon(Icon::Rename),
        ]
        .into_iter()
        .chain(self.organize_entries(pick))
        .chain([
            Entry::Separator,
            Entry::item(
                if self.split.is_some() {
                    More::EndSplit
                } else {
                    More::Split
                },
                Some("Ctrl+\\"),
                self.active
                    .map(|_| pick(Message::Split(SplitMessage::Toggle))),
            )
            .with_icon(Icon::Compare),
            Entry::Separator,
            Entry::item(
                More::Library,
                Some("Ctrl+Shift+L"),
                Some(pick(Message::Library(LibraryMessage::Open))),
            )
            .with_icon(Icon::Library),
            Entry::item(
                More::SearchResults,
                None,
                Some(pick(Message::Search(SearchMessage::Show))),
            )
            .with_icon(Icon::Search),
            Entry::item(
                More::Bookmarks,
                Some("Ctrl+Shift+O"),
                Some(pick(Message::Bookmarks(BookmarkMessage::Open(
                    Pane::Bookmarks,
                )))),
            )
            .with_icon(Icon::Bookmarks),
            Entry::item(
                More::Visits,
                Some("Ctrl+H"),
                Some(pick(Message::Bookmarks(BookmarkMessage::Open(
                    Pane::Visits,
                )))),
            )
            .with_icon(Icon::History),
            Entry::Separator,
            Entry::item(
                More::Settings,
                Some("Ctrl+,"),
                Some(pick(Message::Settings(SettingsMessage::Open(
                    Section::Appearance,
                )))),
            )
            .with_icon(Icon::Settings),
            Entry::item(
                More::About,
                Some("F1"),
                Some(pick(Message::Settings(SettingsMessage::Open(
                    Section::About,
                )))),
            )
            .with_icon(Icon::About),
        ])
        .collect()
    }
}
