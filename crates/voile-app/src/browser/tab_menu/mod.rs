mod explorer;
pub(in crate::browser) mod pointer;

use iced::{Element, Point, Task, clipboard};
use voile_core::graph::markdown_link;

use super::menu::{Entry, Placement};
use super::sidebar::SidebarMessage;
use super::tab::{Content, Tab, TabId};
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::menu::{TabMenuItem, TabNotice};
use pointer::right_pointer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabAction {
    Close,
    CloseOthers,
    CloseSaved,
    Beside,
    ToggleLock,
    ToggleBookmark,
    CopyLink,
    ShowInExplorer,
    ShowInTree,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TabMenuMessage {
    Pointed(Point),
    Open(TabId),
    Close,
    Pick(TabId, TabAction),
    Explored(Result<(), Phrase>),
}

#[derive(Debug, Default)]
pub(crate) struct TabMenu {
    at: Point,
    tab: Option<TabId>,
}

impl TabMenu {
    pub(crate) fn is_open(&self) -> bool {
        self.tab.is_some()
    }

    pub(crate) fn close(&mut self) {
        self.tab = None;
    }
}

fn tab_menu(message: TabMenuMessage) -> Message {
    Message::TabMenu(message)
}

impl Browser {
    pub(super) fn tab_menu(&mut self, message: TabMenuMessage) -> Task<Message> {
        match message {
            TabMenuMessage::Pointed(at) => self.tab_menu.at = at,
            TabMenuMessage::Open(id) => {
                if self.dragging.is_none() {
                    self.menu = false;
                    self.organizer.close_context();
                    self.highlight = None;
                    self.tab_menu.tab = Some(id);
                }
            }
            TabMenuMessage::Close => self.tab_menu.close(),
            TabMenuMessage::Pick(id, action) => {
                self.tab_menu.close();
                return self.run_tab_action(id, action);
            }
            TabMenuMessage::Explored(result) => {
                if let Err(error) = result {
                    self.status = Some(TabNotice::ExplorerFailed { error }.into());
                }
            }
        }
        Task::none()
    }

    fn run_tab_action(&mut self, id: TabId, action: TabAction) -> Task<Message> {
        match action {
            TabAction::Close => self.request_close(id),
            TabAction::CloseOthers => self.request_close_tabs(self.others(id)),
            TabAction::CloseSaved => self.request_close_tabs(self.saved_tabs()),
            TabAction::Beside => self.show_beside(id),
            TabAction::ToggleLock => self.toggle_lock(id),
            TabAction::ToggleBookmark => self.toggle_bookmark(id),
            TabAction::CopyLink => self.copy_link(id),
            TabAction::ShowInExplorer => self.show_in_explorer(id),
            TabAction::ShowInTree => self.show_in_tree(id),
        }
    }

    pub(super) fn with_tab_menu<'a>(&'a self, bar: Element<'a, Message>) -> Element<'a, Message> {
        let area = right_pointer(bar, |at| tab_menu(TabMenuMessage::Pointed(at)));
        let tab = self.tab_menu.tab.and_then(|id| self.tab(id));
        self.with_menu(
            area,
            tab.map(|tab| self.tab_entries(tab)),
            Placement::At(self.tab_menu.at),
            tab_menu(TabMenuMessage::Close),
        )
    }

    fn tab_entries(&self, tab: &Tab) -> Vec<Entry<Message>> {
        let id = tab.id;
        let active = self.active == Some(id);
        let entry =
            |label: TabMenuItem, keys: Option<&'static str>, enabled: bool, action: TabAction| {
                Entry::item(
                    label,
                    keys.filter(|_| active),
                    enabled.then(|| tab_menu(TabMenuMessage::Pick(id, action))),
                )
            };
        let lock = if tab.is_locked() {
            TabMenuItem::Unlock
        } else {
            TabMenuItem::Lock
        };
        let bookmarked = self.is_bookmarked(tab);
        let bookmark = if bookmarked == Some(true) {
            TabMenuItem::RemoveBookmark
        } else {
            TabMenuItem::AddBookmark
        };
        let on_disk = matches!(tab.content, Content::Page(_) | Content::Failed(_));
        let in_library = on_disk && self.library_root(tab).is_some();
        vec![
            entry(TabMenuItem::Close, Some("Ctrl+W"), true, TabAction::Close),
            entry(
                TabMenuItem::CloseOthers,
                None,
                self.tabs.len() > 1,
                TabAction::CloseOthers,
            ),
            entry(
                TabMenuItem::CloseSaved,
                None,
                !self.saved_tabs().is_empty(),
                TabAction::CloseSaved,
            ),
            Entry::Separator,
            entry(
                self.beside_label(),
                None,
                !self.is_shown(id),
                TabAction::Beside,
            ),
            Entry::Separator,
            entry(
                lock,
                Some("Ctrl+E"),
                tab.is_document(),
                TabAction::ToggleLock,
            ),
            entry(
                bookmark,
                Some("Ctrl+D"),
                bookmarked.is_some(),
                TabAction::ToggleBookmark,
            ),
            Entry::Separator,
            entry(TabMenuItem::CopyLink, None, on_disk, TabAction::CopyLink),
            entry(
                TabMenuItem::ShowInExplorer,
                None,
                on_disk,
                TabAction::ShowInExplorer,
            ),
            entry(
                TabMenuItem::ShowInTree,
                None,
                in_library,
                TabAction::ShowInTree,
            ),
        ]
    }

    fn copy_link(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tab(id).filter(|tab| tab.is_document()) else {
            return Task::none();
        };
        let document = tab.content.loaded().map(|loaded| &loaded.document);
        let link = markdown_link(tab.path(), document, self.library_root(tab).as_deref());
        self.status = Some(TabNotice::LinkCopied { link: link.clone() }.into());
        clipboard::write(link)
    }

    fn show_in_explorer(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tab(id).filter(|tab| tab.is_document()) else {
            return Task::none();
        };
        let path = tab.path().to_path_buf();
        if !path.exists() {
            self.status = Some(
                TabNotice::FileGone {
                    path: path.display().to_string(),
                }
                .into(),
            );
            return Task::none();
        }
        Task::perform(async move { explorer::show(&path) }, |result| {
            tab_menu(TabMenuMessage::Explored(result))
        })
    }

    fn show_in_tree(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tab(id).filter(|tab| tab.is_document()) else {
            return Task::none();
        };
        let reveal = Message::Sidebar(SidebarMessage::Reveal(tab.path().to_path_buf()));
        self.activate(id).chain(Task::done(reveal))
    }
}
