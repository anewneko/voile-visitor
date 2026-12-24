pub(in crate::browser) mod chosen;
pub(in crate::browser) mod context;
pub(in crate::browser) mod created;
mod press;
pub(in crate::browser) mod reveal;
mod view;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::library::{Folder, LibraryEntry, LibraryId, document_tree, vanished_folders};
use voile_core::link::HistoryEntry;
use voile_core::session::SidebarState;
use voile_core::watch::same_path;

use super::search::in_background;
use super::{Browser, Go, Message};
use crate::i18n::Phrase;
use crate::i18n::sidebar::Notice;
use chosen::{Chosen, TreeItem};
use context::{TreeMenu, TreeMenuMessage};
use created::Created;

pub(crate) const SIDEBAR_WIDTH: f32 = 240.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SidebarMessage {
    Toggle,
    Shelf(PathBuf),
    Expand(PathBuf),
    CollapseAll(LibraryId),
    Open(PathBuf),
    OpenInBackground(PathBuf),
    Listed(u64, Arc<Shelves>, Vec<PathBuf>),
    Vanished,
    Menu(TreeMenuMessage),
    Hover(PathBuf, bool),
    Choose(TreeItem),
    Unchoose,
    DeleteKey,
    Reveal(PathBuf),
}

pub(crate) type Shelves = HashMap<LibraryId, Result<Folder, Phrase>>;

#[derive(Debug, Default)]
pub(crate) struct Sidebar {
    hidden: bool,
    shelves: Arc<Shelves>,
    expanded: HashSet<PathBuf>,
    collapsed: HashSet<PathBuf>,
    serial: u64,
    revealed: Option<PathBuf>,
    followed: Vec<PathBuf>,
    pending: bool,
    hovered: Option<PathBuf>,
    created: Created,
    chosen: Chosen,
    pub(in crate::browser) menu: TreeMenu,
}

impl Sidebar {
    pub(crate) fn restore(state: SidebarState) -> Self {
        Self {
            hidden: state.hidden,
            expanded: state.expanded.into_iter().collect(),
            collapsed: state.collapsed.into_iter().collect(),
            created: Created::restore(state.created),
            ..Self::default()
        }
    }

    pub(crate) fn state(&self) -> SidebarState {
        let mut expanded: Vec<PathBuf> = self.expanded.iter().cloned().collect();
        let mut collapsed: Vec<PathBuf> = self.collapsed.iter().cloned().collect();
        expanded.sort();
        collapsed.sort();
        SidebarState {
            hidden: self.hidden,
            expanded,
            collapsed,
            created: self.created.folders().to_vec(),
        }
    }

    pub(crate) fn is_shown(&self) -> bool {
        !self.hidden
    }

    pub(crate) fn tree(&self, id: &LibraryId) -> Option<&Result<Folder, Phrase>> {
        self.shelves.get(id)
    }

    pub(crate) fn is_shelf_open(&self, root: &Path) -> bool {
        !self.collapsed.contains(root)
    }

    pub(crate) fn is_folder_open(&self, folder: &Path) -> bool {
        self.expanded.contains(folder)
    }

    pub(crate) fn is_hovered(&self, folder: &Path) -> bool {
        self.hovered.as_deref() == Some(folder)
    }

    fn hover(&mut self, folder: PathBuf, entered: bool) {
        if entered {
            self.hovered = Some(folder);
        } else if self.hovered.as_ref() == Some(&folder) {
            self.hovered = None;
        }
    }

    fn toggle_shelf(&mut self, root: PathBuf) {
        if !self.collapsed.remove(&root) {
            self.collapsed.insert(root);
        }
    }

    fn toggle_folder(&mut self, folder: PathBuf) {
        if !self.expanded.remove(&folder) {
            self.expanded.insert(folder);
        }
    }

    fn collapse_all(&mut self, library: &LibraryEntry) {
        self.expanded.retain(|folder| !library.contains(folder));
        if self
            .revealed
            .as_ref()
            .is_some_and(|document| library.contains(document))
        {
            self.pending = false;
        }
    }

    fn reveal(&mut self, document: &Path) -> bool {
        for tree in self.shelves.values().filter_map(|tree| tree.as_ref().ok()) {
            if let Some(chain) = folders_to(tree, document) {
                self.collapsed.remove(&tree.path);
                self.expanded.extend(chain);
                return true;
            }
        }
        false
    }

    fn follow(&mut self, document: PathBuf, shown: &[PathBuf]) {
        self.followed.retain(|path| shown.contains(path));
        if self.followed.contains(&document) {
            return;
        }
        self.followed.push(document.clone());
        if self.revealed.as_ref() == Some(&document) {
            return;
        }
        self.pending = !self.reveal(&document);
        self.revealed = Some(document);
    }

    pub(in crate::browser) fn expect(&mut self, document: &Path) {
        self.pending = !self.reveal(document);
        self.revealed = Some(document.to_path_buf());
    }

    pub(in crate::browser) fn relocate(&mut self, place: impl Fn(&Path) -> Option<PathBuf>) {
        let follow = |path: &mut PathBuf| {
            if let Some(to) = place(path) {
                *path = to;
            }
        };
        for folders in [&mut self.expanded, &mut self.collapsed] {
            *folders = std::mem::take(folders)
                .into_iter()
                .map(|path| place(&path).unwrap_or(path))
                .collect();
        }
        self.revealed.iter_mut().for_each(follow);
        self.followed.iter_mut().for_each(follow);
        self.created.relocate(follow);
    }

    fn list(&mut self, shelves: Arc<Shelves>) {
        self.shelves = shelves;
        let gone = self.chosen().is_some_and(|item| !self.holds(item));
        if gone {
            self.unchoose();
        }
        if self.pending
            && let Some(document) = self.revealed.clone()
        {
            self.pending = !self.reveal(&document);
        }
    }
}

fn folders_to(folder: &Folder, document: &Path) -> Option<Vec<PathBuf>> {
    if folder
        .documents
        .iter()
        .any(|item| same_path(&item.path, document))
    {
        return Some(Vec::new());
    }
    folder.folders.iter().find_map(|child| {
        let mut chain = folders_to(child, document)?;
        chain.push(child.path.clone());
        Some(chain)
    })
}

impl Browser {
    pub(super) fn sidebar(&mut self, message: SidebarMessage) -> Task<Message> {
        match message {
            SidebarMessage::Toggle => {
                self.sidebar.hidden = !self.sidebar.hidden;
                self.sidebar.unchoose();
                Task::none()
            }
            SidebarMessage::Shelf(root) => {
                self.sidebar.toggle_shelf(root);
                Task::none()
            }
            SidebarMessage::Expand(path) => {
                self.sidebar.toggle_folder(path);
                Task::none()
            }
            SidebarMessage::CollapseAll(id) => {
                let registry = self.libraries.registry();
                if let Some(library) = registry.and_then(|registry| registry.get(&id)) {
                    self.sidebar.collapse_all(library);
                }
                Task::none()
            }
            SidebarMessage::Open(path) => self.open_from_tree(path, false),
            SidebarMessage::OpenInBackground(path) => self.open_from_tree(path, true),
            SidebarMessage::Hover(folder, entered) => {
                self.sidebar.hover(folder, entered);
                Task::none()
            }
            SidebarMessage::Reveal(path) => self.reveal_document(&path),
            SidebarMessage::Listed(serial, shelves, vanished) => {
                if serial != self.sidebar.serial {
                    return Task::none();
                }
                self.sidebar.created.forget(&vanished);
                self.sidebar.list(shelves);
                self.show_created_folder()
            }
            SidebarMessage::Choose(item) => self.choose_item(item),
            SidebarMessage::Unchoose => {
                self.sidebar.unchoose();
                Task::none()
            }
            SidebarMessage::DeleteKey => Task::none(),
            SidebarMessage::Vanished => self.refresh_tree(),
            SidebarMessage::Menu(message) => self.tree_menu(message),
        }
    }

    pub(in crate::browser) fn refresh_tree(&mut self) -> Task<Message> {
        let Some(registry) = self.libraries.registry().cloned() else {
            return Task::none();
        };
        self.sidebar.serial += 1;
        let serial = self.sidebar.serial;
        let mut created = self.sidebar.created.folders().to_vec();
        Task::perform(
            in_background(move || {
                let vanished = vanished_folders(&registry, &created);
                created.retain(|folder| !vanished.contains(folder));
                let list = |entry| {
                    let mut tree = document_tree(&registry, entry).map_err(Phrase::from)?;
                    tree.add_folders(&created);
                    Ok(tree)
                };
                let shelves = registry
                    .entries()
                    .iter()
                    .map(|entry| (entry.id().clone(), list(entry)))
                    .collect::<Shelves>();
                (shelves, vanished)
            }),
            move |listed| {
                let (shelves, vanished) = listed.unwrap_or_default();
                Message::Sidebar(SidebarMessage::Listed(serial, Arc::new(shelves), vanished))
            },
        )
    }

    pub(super) fn reveal_in_sidebar(&mut self) {
        if let Some(tab) = self.active_document() {
            let document = tab.path().to_path_buf();
            let shown: Vec<PathBuf> = self
                .shown_tabs()
                .into_iter()
                .filter_map(|id| self.tab(id))
                .map(|tab| tab.path().to_path_buf())
                .collect();
            self.sidebar.follow(document, &shown);
        }
    }

    fn open_from_tree(&mut self, path: PathBuf, background: bool) -> Task<Message> {
        if background || self.modifiers.command() {
            if self.find_open(&path).is_none() {
                let _ = self.insert_tab(HistoryEntry::new(path.clone(), None));
            }
            self.status = Some(
                Notice::OpenedInBackground {
                    path: path.display().to_string(),
                }
                .into(),
            );
            return Task::none();
        }
        self.sidebar.opens(&path);
        self.open_here(path)
    }

    pub(super) fn open_here(&mut self, path: PathBuf) -> Task<Message> {
        if let Some(id) = self.find_open(&path) {
            return self.activate(id);
        }
        if self.active.is_some() {
            return self.leave_then(Go::Push(HistoryEntry::new(path, None)));
        }
        self.open_tab(HistoryEntry::new(path, None), true)
    }
}
