use std::path::{Path, PathBuf};

use iced::{Element, Point, Task};
use voile_core::library::{LibraryEntry, LibraryId};

use super::SidebarMessage;
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::library::LibraryMessage;
use crate::browser::menu::{Entry, Placement};
use crate::browser::outline::OutlineMessage;
use crate::browser::search::SearchMessage;
use crate::browser::tab_menu::pointer::right_pointer;
use crate::browser::{Browser, Message};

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
            TreeTarget::Folder(path) => create_entries(path),
            TreeTarget::Document(path) => path.parent().map_or_else(Vec::new, create_entries),
        }
    }

    fn shelf_entries(&self, entry: &LibraryEntry) -> Vec<Entry<Message>> {
        let id = entry.id();
        let listed = matches!(self.sidebar.tree(id), Some(Ok(_)));
        let when_listed =
            |label: &str, message| Entry::item(label, None, listed.then_some(message));
        let mut entries = create_entries(entry.root());
        entries.extend([
            Entry::Separator,
            item(
                "在這個書庫搜尋…",
                Message::Search(SearchMessage::ShowIn(id.clone())),
            ),
            when_listed(
                "大綱",
                pick(Message::Outline(OutlineMessage::Open(
                    entry.root().to_path_buf(),
                ))),
            ),
            when_listed(
                "全部收合",
                pick(Message::Sidebar(SidebarMessage::CollapseAll(id.clone()))),
            ),
            Entry::Separator,
            item(
                "重新掃描",
                Message::Library(LibraryMessage::Rescan(id.clone())),
            ),
            item(
                "移除書庫…",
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
            Entry::item("新增書庫…", None, self.libraries.can_add().then_some(add)),
            item("管理書庫…", Message::Library(LibraryMessage::Open)),
        ]
    }
}

fn item(label: &str, message: Message) -> Entry<Message> {
    Entry::item(label, None, Some(pick(message)))
}

fn create_entries(folder: &Path) -> Vec<Entry<Message>> {
    let create = |label, kind| {
        let ask = CreateMessage::Ask(kind, folder.to_path_buf());
        item(label, Message::Create(ask))
    };
    vec![
        create("新增檔案…", NewKind::Document),
        create("新增資料夾…", NewKind::Folder),
    ]
}
