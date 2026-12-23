use std::path::{Path, PathBuf};

use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable;
use iced::{Element, Task};
use voile_core::watch::same_path;

use super::press::presses;
use super::{Sidebar, SidebarMessage};
use crate::browser::delete::DeleteMessage;
use crate::browser::links::{LinkMessage, RelocateMessage};
use crate::browser::rename::RenameMessage;
use crate::browser::update::when_focused;
use crate::browser::{Browser, Message};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TreeItem {
    Document(PathBuf),
    Folder(PathBuf),
}

impl TreeItem {
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Document(path) | Self::Folder(path) => path,
        }
    }

    pub(crate) fn name(&self) -> String {
        let name = self.path().file_name();
        name.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }
}

#[derive(Debug, Default)]
pub(crate) struct Chosen {
    item: Option<TreeItem>,
    opening: Option<PathBuf>,
    current: Option<PathBuf>,
}

impl Sidebar {
    pub(crate) fn chosen(&self) -> Option<&TreeItem> {
        self.chosen.item.as_ref()
    }

    pub(super) fn is_chosen(&self, path: &Path) -> bool {
        self.chosen().is_some_and(|item| item.path() == path)
    }

    pub(super) fn choose(&mut self, item: TreeItem) {
        self.chosen.item = Some(item);
        self.chosen.opening = None;
    }

    pub(in crate::browser) fn unchoose(&mut self) {
        self.chosen.item = None;
    }

    pub(super) fn opens(&mut self, document: &Path) {
        self.chosen.opening = Some(document.to_path_buf());
    }

    fn shown_now(&mut self, current: Option<PathBuf>) {
        if current == self.chosen.current {
            return;
        }
        let opened = self.chosen.opening.take();
        let expected = opened
            .zip(current.as_ref())
            .is_some_and(|(opened, current)| same_path(&opened, current));
        if !expected {
            self.unchoose();
        }
        self.chosen.current = current;
    }
}

fn sidebar(message: SidebarMessage) -> Message {
    Message::Sidebar(message)
}

pub(super) fn choosable<'a>(
    row: impl Into<Element<'a, Message>>,
    item: TreeItem,
) -> Element<'a, Message> {
    presses(row, Some(sidebar(SidebarMessage::Choose(item))), None).into()
}

impl Browser {
    pub(in crate::browser) fn with_tree_focus<'a>(
        &self,
        window: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let lost = || sidebar(SidebarMessage::Unchoose);
        let active = self.sidebar.chosen().is_some();
        presses(window, active.then(lost), active.then(lost)).into()
    }

    pub(super) fn choose_item(&mut self, item: TreeItem) -> Task<Message> {
        self.sidebar.choose(item);
        operate(focusable::unfocus())
    }

    pub(in crate::browser) fn sync_chosen(&mut self) {
        let current = self.active_document().map(|tab| tab.path().to_path_buf());
        self.sidebar.shown_now(current);
    }

    pub(in crate::browser) fn tree_key(&mut self, message: &Message) -> Option<Task<Message>> {
        let ask: fn(TreeItem) -> Message = match message {
            Message::Sidebar(SidebarMessage::DeleteKey) => {
                |item| Message::Delete(DeleteMessage::Ask(item))
            }
            Message::Links(LinkMessage::Relocate(RelocateMessage::Start)) => {
                |item| Message::Rename(RenameMessage::Ask(item))
            }
            _ => return None,
        };
        let deleting = matches!(message, Message::Sidebar(_));
        let Some(item) = self.key_target() else {
            return deleting.then(Task::none);
        };
        let otherwise = (!deleting).then(|| message.clone());
        Some(when_focused(move |typing| {
            if typing {
                otherwise.clone().map_or_else(Task::none, Task::done)
            } else {
                Task::done(ask(item.clone()))
            }
        }))
    }

    fn key_target(&self) -> Option<TreeItem> {
        let covered = self.menu
            || self.tab_menu.is_open()
            || self.organizer.context_open()
            || self.tagging.is_open();
        if covered || !self.sidebar.is_shown() {
            return None;
        }
        if self.sidebar.menu.is_open() {
            return self.sidebar.menu.item();
        }
        self.sidebar.chosen().cloned()
    }
}

#[cfg(test)]
impl Sidebar {
    pub(in crate::browser) fn pretend_chosen(&mut self, document: &Path) {
        self.choose(TreeItem::Document(document.to_path_buf()));
    }
}
