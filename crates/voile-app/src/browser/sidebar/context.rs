use std::path::{Path, PathBuf};

use iced::{Element, Point, Task};
use voile_core::library::{LibraryEntry, LibraryId};

use super::SidebarMessage;
use super::chosen::TreeItem;
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::delete::DeleteMessage;
use crate::browser::library::LibraryMessage;
use crate::browser::menu::{Entry, Placement};
use crate::browser::outline::OutlineMessage;
use crate::browser::rename::RenameMessage;
use crate::browser::search::SearchMessage;
use crate::browser::tab_menu::pointer::right_pointer;
use crate::browser::{Browser, Message};
use crate::i18n::sidebar::TreeMenuItem;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TreeTarget {
    Blank,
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

    pub(super) fn item(&self) -> Option<TreeItem> {
        match self.target.as_ref()? {
            TreeTarget::Folder(path) => Some(TreeItem::Folder(path.clone())),
            TreeTarget::Document(path) => Some(TreeItem::Document(path.clone())),
            TreeTarget::Blank | TreeTarget::Shelf(_) => None,
        }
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
            TreeMenuMessage::Close => {
                self.sidebar.menu.close();
                self.sidebar.unchoose();
            }
            TreeMenuMessage::Pick(message) => {
                let target = self.sidebar.menu.target.take();
                if target.is_none_or(|target| self.still_exists(&target)) {
                    return self.dispatch(*message);
                }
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
            target
                .filter(|target| self.still_exists(target))
                .map(|target| self.tree_entries(target)),
            Placement::At(self.sidebar.menu.at),
            tree_menu(TreeMenuMessage::Close),
        )
    }

    fn still_exists(&self, target: &TreeTarget) -> bool {
        match target {
            TreeTarget::Shelf(id) => self.shelf(id).is_some(),
            TreeTarget::Blank | TreeTarget::Folder(_) | TreeTarget::Document(_) => true,
        }
    }

    fn shelf(&self, id: &LibraryId) -> Option<&LibraryEntry> {
        self.libraries.registry()?.get(id)
    }

    fn tree_entries(&self, target: &TreeTarget) -> Vec<Entry<Message>> {
        match target {
            TreeTarget::Blank => self.list_entries(),
            TreeTarget::Shelf(id) => self
                .shelf(id)
                .map_or_else(Vec::new, |entry| self.shelf_entries(entry)),
            TreeTarget::Folder(path) => {
                let mut entries = create_entries(path);
                entries.extend([
                    Entry::Separator,
                    Entry::item(TreeMenuItem::Outline, None, Some(outline(path))),
                ]);
                item_entries(entries, &TreeItem::Folder(path.clone()))
            }
            TreeTarget::Document(path) => item_entries(
                path.parent().map_or_else(Vec::new, create_entries),
                &TreeItem::Document(path.clone()),
            ),
        }
    }

    fn shelf_entries(&self, entry: &LibraryEntry) -> Vec<Entry<Message>> {
        let id = entry.id();
        let listed = matches!(self.sidebar.tree(id), Some(Ok(_)));
        let when_listed =
            |label: TreeMenuItem, message| Entry::item(label, None, listed.then_some(message));
        let mut entries = create_entries(entry.root());
        entries.extend([
            Entry::Separator,
            item(
                TreeMenuItem::Search,
                Message::Search(SearchMessage::ShowIn(id.clone())),
            ),
            when_listed(TreeMenuItem::Outline, outline(entry.root())),
            when_listed(
                TreeMenuItem::CollapseAll,
                pick(Message::Sidebar(SidebarMessage::CollapseAll(id.clone()))),
            ),
            Entry::Separator,
            item(
                TreeMenuItem::Rescan,
                Message::Library(LibraryMessage::Rescan(id.clone())),
            ),
            item(
                TreeMenuItem::RemoveLibrary,
                Message::Library(LibraryMessage::AskRemove(id.clone())),
            ),
            Entry::Separator,
        ]);
        entries.extend(self.list_entries());
        entries
    }

    fn list_entries(&self) -> Vec<Entry<Message>> {
        let add = pick(Message::Library(LibraryMessage::Add));
        vec![
            Entry::item(
                TreeMenuItem::AddLibrary,
                None,
                self.libraries.can_add().then_some(add),
            ),
            item(
                TreeMenuItem::ManageLibraries,
                Message::Library(LibraryMessage::Open),
            ),
        ]
    }
}

fn outline(folder: &Path) -> Message {
    pick(Message::Outline(OutlineMessage::Open(folder.to_path_buf())))
}

fn item(label: TreeMenuItem, message: Message) -> Entry<Message> {
    Entry::item(label, None, Some(pick(message)))
}

fn item_entries(mut entries: Vec<Entry<Message>>, item: &TreeItem) -> Vec<Entry<Message>> {
    let rename = Message::Rename(RenameMessage::Ask(item.clone()));
    let delete = Message::Delete(DeleteMessage::Ask(item.clone()));
    entries.extend([
        Entry::Separator,
        Entry::item(TreeMenuItem::Rename, Some("F2"), Some(pick(rename))),
        Entry::item(TreeMenuItem::Delete, Some("Delete"), Some(pick(delete))),
    ]);
    entries
}

fn create_entries(folder: &Path) -> Vec<Entry<Message>> {
    let create = |label, kind| {
        let ask = CreateMessage::Ask(kind, folder.to_path_buf());
        item(label, Message::Create(ask))
    };
    vec![
        create(TreeMenuItem::NewFile, NewKind::Document),
        create(TreeMenuItem::NewFolder, NewKind::Folder),
    ]
}
