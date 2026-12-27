use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use iced::futures::channel::{mpsc, oneshot};
use iced::futures::{Stream, StreamExt};
use iced::{Subscription, Task};
use voile_core::draft::ContentHash;
use voile_core::link::ScrollPosition;
use voile_core::watch::{self, Depth, Observation, Reaction, WatchError, Watcher};

use super::drafting::After;
use super::loading::Arrival;
use super::observing::Observed;
use super::tab::{Loaded, TabId};
use super::{Browser, Message};
use crate::conflict::Prompt;
use crate::i18n::saving::Outside;
use crate::render::PageLayout;

const RETRY_DELAY: Duration = Duration::from_millis(300);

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
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        if let Some(loading) = tab.loading.take() {
            return self.load(id, loading.history, loading.arrival);
        }
        let history = tab.history.clone();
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

pub(super) fn retry(path: PathBuf, attempt: u8) -> Task<Message> {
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
