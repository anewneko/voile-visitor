use std::path::{Path, PathBuf};

use iced::futures::Stream;
use iced::futures::channel::mpsc;
use iced::{Subscription, Task};
use voile_core::library::Folder;
use voile_core::watch::{Depth, Watcher, same_path};

use super::chosen::TreeItem;
use super::reveal::{goal_id, show_row};
use super::{Sidebar, SidebarMessage, folders_to};
use crate::browser::{Browser, Message};
use crate::i18n::sidebar::Notice;

#[derive(Debug, Default)]
pub(crate) struct Created {
    folders: Vec<PathBuf>,
    goal: Option<PathBuf>,
    awaited: bool,
}

impl Created {
    pub(super) fn restore(folders: Vec<PathBuf>) -> Self {
        Self {
            folders,
            ..Self::default()
        }
    }

    pub(in crate::browser) fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    fn add(&mut self, folder: PathBuf) {
        if !self.folders.iter().any(|known| same_path(known, &folder)) {
            self.folders.push(folder.clone());
            self.folders.sort();
        }
        self.goal = Some(folder);
        self.awaited = true;
    }

    pub(super) fn relocate(&mut self, follow: impl Fn(&mut PathBuf)) {
        self.folders
            .iter_mut()
            .chain(&mut self.goal)
            .for_each(follow);
        self.folders.sort();
    }

    pub(super) fn forget(&mut self, vanished: &[PathBuf]) {
        self.folders.retain(|folder| !vanished.contains(folder));
    }
}

impl Sidebar {
    pub(super) fn is_goal(&self, folder: &Path) -> bool {
        self.created.goal.as_deref() == Some(folder)
    }

    fn unfold(&mut self, root: &Path, folder: &Path) {
        self.collapsed.remove(root);
        let above = folder.ancestors().skip(1);
        let above = above.take_while(|parent| !same_path(parent, root));
        self.expanded.extend(above.map(Path::to_path_buf));
    }

    pub(super) fn holds(&self, item: &TreeItem) -> bool {
        match item {
            TreeItem::Folder(folder) => self.lists(folder),
            TreeItem::Document(document) => self
                .shelves
                .values()
                .filter_map(|tree| tree.as_ref().ok())
                .any(|tree| folders_to(tree, document).is_some()),
        }
    }

    fn lists(&self, folder: &Path) -> bool {
        self.shelves
            .values()
            .filter_map(|tree| tree.as_ref().ok())
            .any(|tree| contains(tree, folder))
    }
}

fn contains(tree: &Folder, folder: &Path) -> bool {
    tree.folders
        .iter()
        .any(|child| child.path == folder || contains(child, folder))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::browser) struct Watched {
    pub(in crate::browser) root: PathBuf,
    pub(in crate::browser) folders: Vec<PathBuf>,
}

pub(in crate::browser) fn watch_created(watched: &Watched) -> impl Stream<Item = ()> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let folders = watched.folders.clone();
    let report = move || {
        if folders.iter().any(|folder| !folder.is_dir()) {
            let _ = sender.unbounded_send(());
        }
    };
    let changed = report.clone();
    let alive = Watcher::new(&watched.root, Depth::Recursive, move |_| changed()).ok();
    report();
    iced::futures::StreamExt::map(receiver, move |()| {
        let _alive = &alive;
    })
}

impl Browser {
    pub(in crate::browser) fn watched_folders(&self) -> Vec<Watched> {
        let created = self.sidebar.created.folders();
        let watched = self.libraries.entries().iter().map(|entry| Watched {
            root: entry.root().to_path_buf(),
            folders: created
                .iter()
                .filter(|folder| entry.contains(folder))
                .cloned()
                .collect(),
        });
        watched.filter(|one| !one.folders.is_empty()).collect()
    }

    pub(in crate::browser) fn created_subscription(&self) -> Subscription<Message> {
        Subscription::batch(
            self.watched_folders()
                .into_iter()
                .map(|watched| Subscription::run_with(watched, watch_created)),
        )
        .map(|()| Message::Sidebar(SidebarMessage::Vanished))
    }

    pub(in crate::browser) fn folder_created(&mut self, folder: PathBuf) -> Task<Message> {
        self.status = Some(
            Notice::FolderCreated {
                path: folder.display().to_string(),
            }
            .into(),
        );
        let root = self
            .libraries
            .registry()
            .and_then(|registry| registry.library_of(&folder))
            .map(|entry| entry.root().to_path_buf());
        if let Some(root) = root {
            self.sidebar.unfold(&root, &folder);
        }
        self.sidebar.created.add(folder);
        self.refresh_tree()
    }

    pub(super) fn show_created_folder(&mut self) -> Task<Message> {
        let created = &self.sidebar.created;
        let listed = created.awaited
            && created
                .goal
                .as_ref()
                .is_some_and(|goal| self.sidebar.lists(goal));
        if !listed {
            return Task::none();
        }
        self.sidebar.created.awaited = false;
        show_row(goal_id())
    }
}
