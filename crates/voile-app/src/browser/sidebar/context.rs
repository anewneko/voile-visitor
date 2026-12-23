use std::path::PathBuf;

use iced::{Element, Point, Task};
use voile_core::library::LibraryId;

use super::SidebarMessage;
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::menu::{Entry, Placement};
use crate::browser::tab_menu::pointer::right_pointer;
use crate::browser::{Browser, Message};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TreeTarget {
    Shelf(LibraryId),
    Folder(PathBuf),
    Document(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TreeMenuMessage {
    Pointed(Point),
    Open(TreeTarget),
    Close,
    Pick(Box<Message>),
}

#[derive(Debug, Default)]
pub(crate) struct TreeMenu {
    at: Point,
    target: Option<TreeTarget>,
}

impl TreeMenu {
    pub(crate) fn is_open(&self) -> bool {
        self.target.is_some()
    }

    pub(crate) fn close(&mut self) {
        self.target = None;
    }
}

fn tree_menu(message: TreeMenuMessage) -> Message {
    Message::Sidebar(SidebarMessage::Menu(message))
}

fn pick(message: Message) -> Message {
    tree_menu(TreeMenuMessage::Pick(Box::new(message)))
}

impl Browser {
    pub(super) fn tree_menu(&mut self, message: TreeMenuMessage) -> Task<Message> {
        match message {
            TreeMenuMessage::Pointed(at) => self.sidebar.menu.at = at,
            TreeMenuMessage::Open(target) => {
                self.close_menus();
                self.highlight = None;
                self.sidebar.menu.target = Some(target);
            }
            TreeMenuMessage::Close => self.sidebar.menu.close(),
            TreeMenuMessage::Pick(message) => {
                self.sidebar.menu.close();
                return self.dispatch(*message);
            }
        }
        Task::none()
    }

    pub(super) fn with_tree_menu<'a>(
        &'a self,
        tree: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let area = right_pointer(tree, |at| tree_menu(TreeMenuMessage::Pointed(at)));
        let target = self.sidebar.menu.target.as_ref();
        self.with_menu(
            area,
            target.and_then(|target| self.tree_entries(target)),
            Placement::At(self.sidebar.menu.at),
            tree_menu(TreeMenuMessage::Close),
        )
    }

    fn tree_entries(&self, target: &TreeTarget) -> Option<Vec<Entry<Message>>> {
        let folder = self.folder_of(target)?;
        let create = |label: &str, kind: NewKind| {
            let ask = CreateMessage::Ask(kind, folder.clone());
            Entry::item(label, None, Some(pick(Message::Create(ask))))
        };
        Some(vec![
            create("新增檔案…", NewKind::Document),
            create("新增資料夾…", NewKind::Folder),
        ])
    }

    fn folder_of(&self, target: &TreeTarget) -> Option<PathBuf> {
        match target {
            TreeTarget::Shelf(id) => {
                let entry = self.libraries.registry()?.get(id)?;
                Some(entry.root().to_path_buf())
            }
            TreeTarget::Folder(path) => Some(path.clone()),
            TreeTarget::Document(path) => path.parent().map(PathBuf::from),
        }
    }
}
