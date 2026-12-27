use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use voile_core::draft::ContentHash;
use voile_core::library::find_move;
use voile_core::watch::{self, Observation, observe};

use super::tab::TabId;
use super::watching::{Event, retry};
use super::{Browser, Message};
use crate::i18n::Phrase;

const MAX_RETRIES: u8 = 5;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Observed {
    path: PathBuf,
    attempt: u8,
    subjects: Vec<(TabId, Option<ContentHash>)>,
    seen: Option<Result<Arc<Observation>, Phrase>>,
    moved: Vec<(ContentHash, PathBuf)>,
}

impl Browser {
    pub(in crate::browser) fn check(&mut self, changed: &Path, attempt: u8) -> Task<Message> {
        let mut paths: Vec<PathBuf> = Vec::new();
        for tab in &mut self.tabs {
            if let Some(loading) = &mut tab.loading
                && watch::concerns(changed, &loading.history.current().path)
            {
                loading.stale = true;
            }
            if watch::concerns(changed, tab.path())
                && !paths.iter().any(|path| watch::same_path(path, tab.path()))
            {
                paths.push(tab.path().to_path_buf());
            }
        }
        Task::batch(
            paths
                .into_iter()
                .map(|path| self.look_at(path, attempt))
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn look_at(&mut self, path: PathBuf, attempt: u8) -> Task<Message> {
        if let Some(again) = self.disk.observing.get_mut(&path) {
            *again = true;
            return Task::none();
        }
        let subjects: Vec<(TabId, Option<ContentHash>)> = self
            .tabs
            .iter()
            .filter(|tab| tab.is_document() && watch::same_path(tab.path(), &path))
            .map(|tab| (tab.id, tab.content.loaded().map(|loaded| loaded.base)))
            .collect();
        if subjects.is_empty() {
            return Task::none();
        }
        self.disk.observing.insert(path.clone(), false);
        let registry = self.libraries.registry().cloned();
        let lane = path.clone();
        let lost = Observed {
            path: path.clone(),
            attempt,
            subjects: subjects.clone(),
            seen: None,
            moved: Vec::new(),
        };
        self.disk.read(
            &lane,
            move || {
                let seen = observe(&path).map(Arc::new).map_err(Phrase::from);
                let gone = matches!(seen.as_deref(), Ok(Observation::Missing));
                let bases = subjects.iter().filter_map(|(_, base)| *base);
                let moved = registry.iter().filter(|_| gone).flat_map(|registry| {
                    bases.clone().filter_map(|base| {
                        let record = find_move(registry, &path, base).ok().flatten()?;
                        record.to.exists().then_some((base, record.to))
                    })
                });
                Observed {
                    moved: moved.collect(),
                    seen: Some(seen),
                    subjects,
                    path,
                    attempt,
                }
            },
            |observed| Message::Watch(Event::Observed(Arc::new(observed.unwrap_or(lost)))),
        )
    }

    pub(super) fn observed(&mut self, observed: &Observed) -> Task<Message> {
        let path = &observed.path;
        let mut again = self.disk.observing.remove(path).unwrap_or(false);
        let Some(Ok(seen)) = &observed.seen else {
            return if again {
                self.look_at(path.clone(), 0)
            } else if observed.attempt < MAX_RETRIES {
                retry(path.clone(), observed.attempt + 1)
            } else {
                Task::none()
            };
        };
        let mut tasks = Vec::new();
        for (id, base) in &observed.subjects {
            let Some(tab) = self
                .tab_mut(*id)
                .filter(|tab| watch::same_path(tab.path(), path))
            else {
                continue;
            };
            let waits = tab.loading.is_some();
            let gone = **seen == Observation::Missing;
            match (tab.content.loaded_mut(), base) {
                (None, _) if waits || gone => {}
                (None, _) => tasks.push(self.reload_tab(*id)),
                (Some(loaded), _)
                    if loaded.saving.is_some() || (gone && loaded.draft_writing.is_some()) =>
                {
                    loaded.recheck = true;
                }
                (Some(loaded), Some(base)) if loaded.base == *base => {
                    let moved = observed.moved.iter().find(|(from, _)| from == base);
                    tasks.push(match moved {
                        Some((_, to)) => self.moved_away(*id, path, to),
                        None => self.react(*id, seen, None),
                    });
                }
                _ => again = true,
            }
        }
        if again {
            tasks.push(self.look_at(path.clone(), 0));
        }
        Task::batch(tasks)
    }
}
