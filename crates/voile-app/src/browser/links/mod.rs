mod broken;
mod check;
mod follow;
mod moving;
mod open;
mod relocate;
mod repair;
mod view;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::graph::{Backlink, BrokenLink, BrokenTarget};
use voile_core::library::LibraryId;

use super::tab::TabId;
use super::{Browser, Message};
use crate::i18n::Phrase;
use follow::Moves;
pub(super) use moving::Change;
pub(crate) use moving::Relocation;
pub(crate) use relocate::RelocateMessage;
pub(super) use repair::repair_view;
pub(crate) use repair::{RepairForm, RepairMessage};
#[cfg(test)]
pub(crate) use repair::{Review, Stage};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LinkMessage {
    Checked(TabId, Arc<Checked>),
    ToggleBacklinks,
    Backlink(usize),
    Listed(LibraryId, u64, Arc<Result<Vec<BrokenLink>, Phrase>>),
    ToggleBroken(LibraryId),
    Broken {
        library: LibraryId,
        index: usize,
        background: bool,
    },
    Relocate(RelocateMessage),
    Repair(RepairMessage),
    Moves(LibraryId, u64, Option<Arc<Moves>>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Checked {
    pub(crate) serial: u64,
    pub(crate) path: PathBuf,
    pub(crate) backlinks: Result<Option<Vec<Backlink>>, Phrase>,
    pub(crate) broken: HashMap<String, BrokenTarget>,
}

#[derive(Debug, Default)]
pub(crate) struct Links {
    pub(crate) collapsed: bool,
    revision: u64,
    revisions: HashMap<LibraryId, u64>,
    serial: u64,
    subjects: Vec<check::Subject>,
    shown: HashMap<TabId, Arc<Checked>>,
    lists: HashMap<LibraryId, broken::BrokenList>,
    expanded: HashSet<LibraryId>,
    moves_seen: HashMap<LibraryId, i64>,
    moves_serial: HashMap<LibraryId, u64>,
}

impl Links {
    pub(crate) fn index_changed(&mut self, id: &LibraryId) {
        self.revision += 1;
        *self.revisions.entry(id.clone()).or_default() += 1;
    }

    fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
}

fn links(message: LinkMessage) -> Message {
    Message::Links(message)
}

impl Browser {
    pub(super) fn links(&mut self, message: LinkMessage) -> Task<Message> {
        match message {
            LinkMessage::Checked(tab, checked) => {
                self.checked(tab, checked);
                Task::none()
            }
            LinkMessage::ToggleBacklinks => {
                self.links.collapsed = !self.links.collapsed;
                Task::none()
            }
            LinkMessage::Backlink(index) => self.open_backlink(index),
            LinkMessage::Listed(library, revision, result) => {
                self.listed(&library, revision, result);
                Task::none()
            }
            LinkMessage::ToggleBroken(library) => {
                if !self.links.expanded.remove(&library) {
                    self.links.expanded.insert(library);
                }
                Task::none()
            }
            LinkMessage::Broken {
                library,
                index,
                background,
            } => self.open_broken(&library, index, background),
            LinkMessage::Relocate(message) => self.moving(message),
            LinkMessage::Repair(message) => self.repairing(message),
            LinkMessage::Moves(library, serial, Some(moves)) => {
                self.follow_records(library, serial, &moves)
            }
            LinkMessage::Moves(_, _, None) => Task::none(),
        }
    }

    pub(super) fn sync_links(&mut self) -> Task<Message> {
        Task::batch([self.check_shown(), self.list_broken()])
    }
}
