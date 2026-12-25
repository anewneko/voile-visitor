mod access;
mod beside;
mod dialog;
mod mark;
mod removal;
mod view;
mod worker;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use iced::{Subscription, Task};
use voile_core::library::{Access, LibraryEntry, LibraryId, Registry};

use super::dialog::Dialog;
use super::timer::after;
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::i18n::library::{Notice, Page};
pub(super) use beside::beside;
#[cfg(test)]
pub(super) use mark::{ACCESS_MARK, HEIGHT as MARK_HEIGHT};
pub(super) use removal::remove_view;
pub(crate) use worker::{Job, Status, watch_library};

const DISCARD_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LibraryMessage {
    Open,
    Add,
    Chosen(Option<PathBuf>),
    Rescan(LibraryId),
    SetAccess(LibraryId, Access),
    AskRemove(LibraryId),
    Remove(LibraryId),
    Discard(LibraryEntry),
    Worker(LibraryId, Status),
}

#[derive(Debug, Default)]
pub(crate) struct Libraries {
    registry: Option<Registry>,
    problem: Option<Phrase>,
    status: HashMap<LibraryId, Status>,
    counts: HashMap<LibraryId, usize>,
    archived: HashMap<LibraryId, usize>,
    jobs: HashMap<LibraryId, (u64, bool)>,
    next_generation: u64,
}

impl Libraries {
    pub(crate) fn load() -> Self {
        match Registry::in_config_dir() {
            Ok(registry) => Self::new(registry),
            Err(error) => Self {
                problem: Some(
                    Notice::ListUnreadable {
                        error: error.into(),
                    }
                    .into(),
                ),
                ..Self::default()
            },
        }
    }

    pub(crate) fn new(registry: Registry) -> Self {
        Self {
            registry: Some(registry),
            ..Self::default()
        }
    }

    pub(crate) fn registry(&self) -> Option<&Registry> {
        self.registry.as_ref()
    }

    pub(crate) fn entries(&self) -> &[LibraryEntry] {
        self.registry.as_ref().map_or(&[], Registry::entries)
    }

    pub(crate) fn status(&self, id: &LibraryId) -> &Status {
        self.status.get(id).unwrap_or(&Status::Opening)
    }

    pub(crate) fn problem(&self) -> Option<&Phrase> {
        self.problem.as_ref()
    }

    pub(crate) fn count(&self, id: &LibraryId) -> Option<usize> {
        self.counts.get(id).copied()
    }

    pub(crate) fn archived(&self, id: &LibraryId) -> usize {
        self.archived.get(id).copied().unwrap_or(0)
    }

    pub(crate) fn can_add(&self) -> bool {
        self.registry.is_some()
    }

    pub(crate) fn jobs(&self) -> Vec<Job> {
        let Some(registry) = &self.registry else {
            return Vec::new();
        };
        registry
            .entries()
            .iter()
            .map(|entry| {
                let (generation, rebuild) =
                    self.jobs.get(entry.id()).copied().unwrap_or((0, false));
                Job {
                    entry: entry.clone(),
                    index_file: registry.index_file(entry),
                    generation,
                    rebuild,
                }
            })
            .collect()
    }
}

impl Browser {
    pub(super) fn library_subscription(&self) -> Subscription<Message> {
        Subscription::batch(
            self.libraries
                .jobs()
                .into_iter()
                .map(|job| Subscription::run_with(job, watch_library)),
        )
        .map(|(id, status)| Message::Library(LibraryMessage::Worker(id, status)))
    }

    pub(super) fn library(&mut self, message: LibraryMessage) -> Task<Message> {
        match message {
            LibraryMessage::Open => self.open_library_dialog(),
            LibraryMessage::Add => pick_folder(),
            LibraryMessage::Chosen(Some(root)) => {
                self.add_library(&root);
                Task::none()
            }
            LibraryMessage::Chosen(None) => Task::none(),
            LibraryMessage::Rescan(id) => {
                self.rescan_library(id);
                Task::none()
            }
            LibraryMessage::SetAccess(id, access) => {
                self.set_library_access(&id, access);
                Task::none()
            }
            LibraryMessage::AskRemove(id) => self.ask_to_remove(&id),
            LibraryMessage::Remove(id) => {
                if matches!(self.dialog, Some(Dialog::RemoveLibrary(_))) {
                    self.dialog = None;
                }
                self.remove_library(&id)
            }
            LibraryMessage::Discard(entry) => {
                if let Some(registry) = &self.libraries.registry
                    && registry.get(entry.id()).is_none()
                {
                    let _ = registry.discard_index(&entry);
                }
                Task::none()
            }
            LibraryMessage::Worker(id, status) => {
                let ready = matches!(status, Status::Ready { .. });
                self.library_status(id.clone(), status);
                if ready {
                    self.index_changed(&id)
                } else {
                    Task::none()
                }
            }
        }
    }

    pub(super) fn index_changed(&mut self, id: &LibraryId) -> Task<Message> {
        self.links.index_changed(id);
        let followed = self.follow_moves(id);
        Task::batch([
            self.refresh_search(),
            self.refresh_tags(),
            self.refresh_tree(),
            self.refresh_outline(),
            followed,
        ])
    }

    fn add_library(&mut self, root: &std::path::Path) {
        let libraries = &mut self.libraries;
        let Some(registry) = &mut libraries.registry else {
            return;
        };
        match registry.add(root) {
            Ok(entry) => {
                libraries.problem = None;
                self.status = Some(Notice::Added { name: entry.name() }.into());
            }
            Err(error) => {
                let error = error.into();
                let problem = Phrase::from(Notice::NotAdded { error });
                libraries.problem = Some(problem.clone());
                self.status = Some(problem);
            }
        }
    }

    fn rescan_library(&mut self, id: LibraryId) {
        let libraries = &mut self.libraries;
        let Some(entry) = libraries.registry.as_ref().and_then(|r| r.get(&id)) else {
            return;
        };
        self.status = Some(Notice::Rescanning { name: entry.name() }.into());
        libraries.next_generation += 1;
        libraries
            .jobs
            .insert(id.clone(), (libraries.next_generation, true));
        libraries.status.insert(id, Status::Opening);
    }

    fn remove_library(&mut self, id: &LibraryId) -> Task<Message> {
        let libraries = &mut self.libraries;
        let Some(registry) = &mut libraries.registry else {
            return Task::none();
        };
        match registry.remove(id) {
            Ok(Some(entry)) => {
                libraries.status.remove(id);
                libraries.counts.remove(id);
                libraries.archived.remove(id);
                libraries.jobs.remove(id);
                self.status = Some(Notice::Removed { name: entry.name() }.into());
                let discard = after(
                    DISCARD_DELAY,
                    Message::Library(LibraryMessage::Discard(entry)),
                );
                Task::batch([
                    discard,
                    self.refresh_tags(),
                    self.refresh_tree(),
                    self.refresh_outline(),
                ])
            }
            Ok(None) => Task::none(),
            Err(error) => {
                let error = error.into();
                self.status = Some(Notice::NotRemoved { error }.into());
                Task::none()
            }
        }
    }

    fn library_status(&mut self, id: LibraryId, status: Status) {
        let Some(entry) = self.libraries.registry.as_ref().and_then(|r| r.get(&id)) else {
            return;
        };
        if let Status::Ready { count, .. } | Status::Unavailable { count, .. } = &status {
            self.libraries.counts.insert(id.clone(), *count);
        }
        if let Status::Ready { archived, .. } = &status {
            self.libraries.archived.insert(id.clone(), *archived);
        }
        match &status {
            Status::Ready { rebuilt: true, .. } => {
                self.status = Some(Notice::IndexRebuilt { name: entry.name() }.into());
            }
            Status::Failed(error) => {
                self.status = Some(
                    Notice::IndexFailed {
                        name: entry.name(),
                        error: error.clone(),
                    }
                    .into(),
                );
            }
            _ => {}
        }
        self.libraries.status.insert(id, status);
    }
}

fn pick_folder() -> Task<Message> {
    let dialog = rfd::AsyncFileDialog::new().set_title(Page::FolderPicker.to_string());
    Task::perform(
        async move {
            dialog
                .pick_folder()
                .await
                .map(|folder| folder.path().to_path_buf())
        },
        |root| Message::Library(LibraryMessage::Chosen(root)),
    )
}
