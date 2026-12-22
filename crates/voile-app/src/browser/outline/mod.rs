mod entry;
mod tab;
mod view;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use iced::widget::Id;
use voile_core::library::{OutlineDocument, outline};
use voile_core::session::OutlineNode;

use super::search::in_background;
use super::tab::Tab;
use super::{Browser, Message};

const NOT_IN_LIBRARY: &str = "這個資料夾不在任何書庫中（書庫可能已被移除）";

pub(crate) type Listed = Result<Arc<Vec<OutlineDocument>>, String>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OutlineMessage {
    Open(PathBuf),
    Listed(u64, Listed),
    Filter(String),
    IncludeArchived(bool),
    Toggle(OutlineNode),
    ExpandAll,
    CollapseAll,
    Pick {
        path: PathBuf,
        anchor: Option<String>,
        background: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Listing {
    Loading,
    Ready(Arc<Vec<OutlineDocument>>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OutlinePage {
    pub(crate) folder: PathBuf,
    pub(crate) listing: Listing,
    pub(crate) collapsed: HashSet<OutlineNode>,
    pub(crate) filter: String,
    pub(crate) include_archived: bool,
    serial: u64,
}

impl OutlinePage {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            listing: Listing::Loading,
            collapsed: HashSet::new(),
            filter: String::new(),
            include_archived: false,
            serial: 0,
        }
    }

    pub(crate) fn title(&self) -> String {
        format!("大綱：{}", folder_name(&self.folder))
    }

    pub(crate) fn hint(&self) -> String {
        format!("大綱：{}", self.folder.display())
    }

    pub(crate) fn is_collapsed(&self, node: &OutlineNode) -> bool {
        self.filter.trim().is_empty() && self.collapsed.contains(node)
    }

    fn toggle(&mut self, node: OutlineNode) {
        if !self.collapsed.remove(&node) {
            self.collapsed.insert(node);
        }
    }

    fn collapse_all(&mut self) {
        if let Listing::Ready(documents) = &self.listing {
            self.collapsed.extend(
                documents
                    .iter()
                    .map(|document| OutlineNode::document(document.path.clone())),
            );
        }
    }
}

pub(crate) fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub(crate) fn input_id() -> Id {
    Id::new("outline-filter")
}

fn outlined(message: OutlineMessage) -> Message {
    Message::Outline(message)
}

impl Browser {
    pub(super) fn outlining(&mut self, message: OutlineMessage) -> Task<Message> {
        match message {
            OutlineMessage::Open(folder) => self.open_outline_tab(folder),
            OutlineMessage::Listed(serial, listed) => {
                if let Some(page) = self.outline_page_mut().filter(|page| page.serial == serial) {
                    page.listing = match listed {
                        Ok(documents) => Listing::Ready(documents),
                        Err(reason) => Listing::Failed(reason),
                    };
                }
                Task::none()
            }
            OutlineMessage::Pick {
                path,
                anchor,
                background,
            } => self.pick_heading(&path, anchor, background),
            message => {
                if let Some(page) = self.outline_page_mut() {
                    edit_page(page, message);
                }
                Task::none()
            }
        }
    }

    pub(in crate::browser) fn refresh_outline(&mut self) -> Task<Message> {
        let registry = self.libraries.registry().cloned();
        let Some(page) = self.outline_page_mut() else {
            return Task::none();
        };
        page.serial += 1;
        let serial = page.serial;
        let folder = page.folder.clone();
        let Some(registry) = registry else {
            page.listing = Listing::Failed(NOT_IN_LIBRARY.to_owned());
            return Task::none();
        };
        Task::perform(
            in_background(move || {
                let entry = registry
                    .library_of(&folder)
                    .ok_or_else(|| NOT_IN_LIBRARY.to_owned())?;
                outline(&registry, entry, &folder)
                    .map(Arc::new)
                    .map_err(|error| error.to_string())
            }),
            move |listed| {
                let listed = listed.unwrap_or_else(|| Err("無法啟動背景工作".to_owned()));
                outlined(OutlineMessage::Listed(serial, listed))
            },
        )
    }

    fn pick_heading(
        &mut self,
        path: &Path,
        anchor: Option<String>,
        background: bool,
    ) -> Task<Message> {
        if !path.is_file() {
            self.status = Some(format!(
                "找不到這份文件，可能已被移動、改名或刪除：{}",
                path.display()
            ));
            return Task::none();
        }
        self.open_at_anchor(path, anchor, background || self.modifiers.command())
    }

    fn outline_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.outline_page().is_some())
    }

    fn outline_page_mut(&mut self) -> Option<&mut OutlinePage> {
        self.tabs.iter_mut().find_map(Tab::outline_page_mut)
    }
}

fn edit_page(page: &mut OutlinePage, message: OutlineMessage) {
    match message {
        OutlineMessage::Filter(text) => page.filter = text,
        OutlineMessage::IncludeArchived(include) => page.include_archived = include,
        OutlineMessage::Toggle(node) => page.toggle(node),
        OutlineMessage::ExpandAll => page.collapsed.clear(),
        OutlineMessage::CollapseAll => page.collapse_all(),
        OutlineMessage::Open(_) | OutlineMessage::Listed(..) | OutlineMessage::Pick { .. } => {}
    }
}
