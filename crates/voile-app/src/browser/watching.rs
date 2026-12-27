use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use iced::futures::channel::{mpsc, oneshot};
use iced::futures::{Stream, StreamExt};
use iced::{Subscription, Task};
use voile_core::draft::ContentHash;
use voile_core::library::find_move;
use voile_core::link::ScrollPosition;
use voile_core::watch::{self, Depth, Observation, Reaction, WatchError, Watcher, observe};

use super::drafting::After;
use super::loading::Arrival;
use super::tab::{Loaded, TabId};
use super::{Browser, Message};
use crate::conflict::Prompt;
use crate::i18n::Phrase;
use crate::i18n::saving::Outside;
use crate::render::PageLayout;

const RETRY_DELAY: Duration = Duration::from_millis(300);
const MAX_RETRIES: u8 = 5;

pub(super) type Top = Option<(usize, f32)>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    Changed(Vec<PathBuf>),
    Retry(PathBuf, u8),
    Observed(Arc<Observed>),
    Measured {
        tab: TabId,
        layout: Option<PageLayout>,
        base: ContentHash,
        seen: Arc<Observation>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Observed {
    path: PathBuf,
    attempt: u8,
    subjects: Vec<(TabId, Option<ContentHash>)>,
    seen: Option<Result<Arc<Observation>, Phrase>>,
    moved: Vec<(ContentHash, PathBuf)>,
}

impl Browser {
    pub(super) fn watch_subscription(&self) -> Subscription<Message> {
        let folders: BTreeSet<PathBuf> = self
            .tabs
            .iter()
            .filter_map(|tab| tab.path().parent().map(Path::to_path_buf))
            .filter(|folder| !self.is_resting(folder))
            .collect();
        Subscription::batch(
            folders
                .into_iter()
                .map(|folder| Subscription::run_with(folder, watch_folder)),
        )
        .map(Message::Watch)
    }

    pub(super) fn is_resting(&self, folder: &Path) -> bool {
        let resting = self.resting.as_deref();
        resting.is_some_and(|above| is_within(folder, above))
    }

    pub(super) fn watching(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Changed(paths) => Task::batch(
                paths
                    .iter()
                    .map(|path| self.check(path, 0))
                    .collect::<Vec<_>>(),
            ),
            Event::Retry(path, attempt) => self.check(&path, attempt),
            Event::Observed(observed) => self.observed(&observed),
            Event::Measured {
                tab,
                layout,
                base,
                seen,
            } => {
                let top = layout.as_ref().and_then(PageLayout::top_block);
                if self.base_of(tab) == Some(base) {
                    self.react(tab, &seen, Some(top))
                } else {
                    self.recheck_later(tab)
                }
            }
        }
    }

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

    fn look_at(&mut self, path: PathBuf, attempt: u8) -> Task<Message> {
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

    fn observed(&mut self, observed: &Observed) -> Task<Message> {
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

    fn base_of(&self, id: TabId) -> Option<ContentHash> {
        self.tab(id)?.content.loaded().map(|loaded| loaded.base)
    }

    fn recheck_later(&mut self, id: TabId) -> Task<Message> {
        if let Some(loaded) = self.loaded(id) {
            loaded.recheck = true;
        }
        self.recheck(id)
    }

    pub(super) fn recheck(&mut self, id: TabId) -> Task<Message> {
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        let busy = loaded.saving.is_some() || loaded.draft_writing.is_some();
        if busy || !std::mem::take(&mut loaded.recheck) {
            return Task::none();
        }
        self.look_at(path, 0)
    }

    pub(super) fn react(
        &mut self,
        id: TabId,
        seen: &Arc<Observation>,
        measured: Option<Top>,
    ) -> Task<Message> {
        let shown = self.is_shown(id);
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return Task::none();
        };
        let path = tab.path().to_path_buf();
        let Some(loaded) = tab.content.loaded_mut() else {
            return Task::none();
        };
        let base = loaded.base;
        match seen.react(&path, base, loaded.editor.is_modified()) {
            Ok(Reaction::Ignore) => {
                loaded.quiet = false;
                Task::none()
            }
            Ok(Reaction::Reload(text)) => {
                if shown && measured.is_none() {
                    let seen = Arc::clone(seen);
                    return loaded.page.measure().collect().map(move |layouts| {
                        Message::Watch(Event::Measured {
                            tab: id,
                            layout: layouts.into_iter().next(),
                            base,
                            seen: Arc::clone(&seen),
                        })
                    });
                }
                let top = measured.unwrap_or_else(|| {
                    tab.history
                        .current()
                        .position
                        .map(|position| (position.block, position.within))
                });
                let path = path.display().to_string();
                if !std::mem::take(&mut loaded.quiet) {
                    self.status = Some(Outside::Reloaded { path }.into());
                }
                self.reload_in_place(id, text, top)
            }
            Ok(Reaction::Conflict) => {
                if loaded.prompt.is_none() {
                    loaded.prompt = Some(Prompt::SaveConflict { closing: false });
                    let path = path.display().to_string();
                    self.status = Some(Outside::Unsaved { path }.into());
                }
                Task::none()
            }
            Ok(Reaction::Missing) => self.vanished(id),
            Err(WatchError::InvalidUtf8 { .. }) => self.reload_tab(id),
            Err(_) => Task::none(),
        }
    }

    fn vanished(&mut self, id: TabId) -> Task<Message> {
        let Some(loaded) = self.loaded(id) else {
            return Task::none();
        };
        if !loaded.editor.is_modified() {
            return self.reload_tab(id);
        }
        loaded.draft_dirty = true;
        self.settle(vec![id], After::Vanish(id))
    }

    pub(super) fn leave_vanished(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tab(id) else {
            return Task::none();
        };
        let path = tab.path().display().to_string();
        self.status = Some(Outside::GoneWithDraft { path }.into());
        self.reload_tab(id)
    }

    pub(in crate::browser) fn reload_tab(&mut self, id: TabId) -> Task<Message> {
        let Some(history) = self.tab(id).map(|tab| tab.heading_to().clone()) else {
            return Task::none();
        };
        self.load(id, history, Arrival::Plain)
    }

    fn reload_in_place(&mut self, id: TabId, text: String, top: Top) -> Task<Message> {
        let shown = self.is_shown(id);
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return Task::none();
        };
        let Some(loaded) = tab.content.loaded_mut() else {
            return Task::none();
        };
        let anchor = top.and_then(|(index, within)| {
            let block = loaded.document.blocks().get(index)?;
            Some((block.id(), index, within))
        });
        refresh(loaded, text);
        let Some((block, index, within)) = anchor else {
            return Task::none();
        };
        let index = loaded.document.index_of(block).unwrap_or(index);
        if shown {
            loaded.page.scroll_to_block(index, within)
        } else {
            tab.history.current_mut().position = Some(ScrollPosition {
                block: index,
                within,
            });
            Task::none()
        }
    }

    fn loaded(&mut self, id: TabId) -> Option<&mut Loaded> {
        self.tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.content.loaded_mut())
    }
}

pub(super) fn refresh(loaded: &mut Loaded, text: String) {
    loaded.base = ContentHash::of(&text);
    loaded.document.set_source(text);
    loaded.page.sync(&loaded.document);
    loaded.editor.reloaded(&loaded.document);
}

pub(super) fn retry_soon(path: PathBuf) -> Task<Message> {
    retry(path, 1)
}

pub(super) fn is_within(path: &Path, folder: &Path) -> bool {
    path.ancestors()
        .any(|above| watch::same_path(above, folder))
}

#[expect(
    clippy::ptr_arg,
    reason = "Subscription::run_with 的建構函式必須是 fn(&D)，D 是訂閱的識別資料"
)]
pub(super) fn watch_folder(folder: &PathBuf) -> impl Stream<Item = Event> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let watcher = Watcher::new(folder, Depth::Shallow, move |paths| {
        let _ = sender.unbounded_send(paths);
    })
    .ok();
    receiver.map(move |paths| {
        let _alive = &watcher;
        Event::Changed(paths)
    })
}

fn retry(path: PathBuf, attempt: u8) -> Task<Message> {
    let message = Message::Watch(Event::Retry(path, attempt));
    Task::perform(
        async move {
            let (sender, receiver) = oneshot::channel();
            std::thread::spawn(move || {
                std::thread::sleep(RETRY_DELAY);
                let _ = sender.send(());
            });
            let _ = receiver.await;
        },
        move |()| message.clone(),
    )
}
