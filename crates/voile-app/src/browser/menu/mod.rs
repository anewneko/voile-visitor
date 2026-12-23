mod keys;
mod list;
mod popup;

#[cfg(test)]
mod tests;

use iced::widget::{button, text, tooltip};
use iced::{Element, Task};

use super::bookmarks::{BookmarkMessage, Pane};
use super::library::LibraryMessage;
use super::links::{LinkMessage, RelocateMessage};
use super::search::SearchMessage;
use super::settings::{Section, SettingsMessage};
use super::split::SplitMessage;
use super::view::{BAR_TEXT_SIZE, hint};
use super::{Browser, Message};
use crate::theme;
use keys::{Step, target};
use list::{actions, panel};
use popup::popup;

pub(crate) use list::Entry;
pub(crate) use popup::Placement;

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
        let more = button(text("⋯").size(BAR_TEXT_SIZE))
            .on_press(Message::Menu(MenuMessage::Open))
            .padding([5, 12])
            .style(if self.menu {
                theme::style::selected_button
            } else {
                theme::style::secondary_button
            });
        let anchor = tooltip(more, hint("更多動作與設定"), tooltip::Position::Bottom);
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
            Entry::item("開啟檔案…", Some("Ctrl+O"), Some(pick(Message::OpenDialog))),
            Entry::item(
                "儲存",
                Some("Ctrl+S"),
                can_save.then(|| pick(Message::Save)),
            ),
            Entry::item(
                "重新載入",
                Some("F5"),
                document.then(|| pick(Message::Reload)),
            ),
            Entry::item(
                "改名／移動…",
                Some("F2"),
                self.can_move().then(|| {
                    pick(Message::Links(LinkMessage::Relocate(
                        RelocateMessage::Start,
                    )))
                }),
            ),
        ]
        .into_iter()
        .chain(self.organize_entries(pick))
        .chain([
            Entry::Separator,
            Entry::item(
                if self.split.is_some() {
                    "結束左右對照"
                } else {
                    "左右對照"
                },
                Some("Ctrl+\\"),
                self.active
                    .map(|_| pick(Message::Split(SplitMessage::Toggle))),
            ),
            Entry::Separator,
            Entry::item(
                "書庫",
                Some("Ctrl+Shift+L"),
                Some(pick(Message::Library(LibraryMessage::Open))),
            ),
            Entry::item(
                "搜尋結果",
                None,
                Some(pick(Message::Search(SearchMessage::Show))),
            ),
            Entry::item(
                "書籤",
                Some("Ctrl+Shift+O"),
                Some(pick(Message::Bookmarks(BookmarkMessage::Open(
                    Pane::Bookmarks,
                )))),
            ),
            Entry::item(
                "閱讀紀錄",
                Some("Ctrl+H"),
                Some(pick(Message::Bookmarks(BookmarkMessage::Open(
                    Pane::Visits,
                )))),
            ),
            Entry::Separator,
            Entry::item(
                "設定",
                Some("Ctrl+,"),
                Some(pick(Message::Settings(SettingsMessage::Open(
                    Section::Appearance,
                )))),
            ),
            Entry::item(
                "關於",
                Some("F1"),
                Some(pick(Message::Settings(SettingsMessage::Open(
                    Section::About,
                )))),
            ),
        ])
        .collect()
    }
}
