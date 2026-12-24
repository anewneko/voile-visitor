use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use iced::futures::channel::{mpsc, oneshot};
use iced::futures::{Stream, StreamExt};
use iced::{Subscription, Task};
use voile_core::draft::ContentHash;
use voile_core::link::ScrollPosition;
use voile_core::watch::{self, Depth, Reaction, WatchError, Watcher};

use super::tab::{Loaded, TabId};
use super::{Browser, Message};
use crate::conflict::Prompt;
use crate::i18n::saving::Outside;
use crate::render::PageLayout;

const RETRY_DELAY: Duration = Duration::from_millis(300);
const MAX_RETRIES: u8 = 5;

pub(super) type Top = Option<(usize, f32)>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    Changed(Vec<PathBuf>),
    Retry(PathBuf, u8),
    Measured(TabId, Option<PageLayout>),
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
            Event::Measured(id, layout) => {
                let top = layout.as_ref().and_then(PageLayout::top_block);
                let path = self
                    .tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .map(|tab| tab.path().to_path_buf());
                match (self.check_tab(id, Some(top)), path) {
                    (Some(task), _) => task,
                    (None, Some(path)) => retry(path, 1),
                    (None, None) => Task::none(),
                }
            }
        }
    }

    pub(in crate::browser) fn check(&mut self, changed: &Path, attempt: u8) -> Task<Message> {
        let ids: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|tab| watch::concerns(changed, tab.path()))
            .map(|tab| tab.id)
            .collect();
        let mut tasks = Vec::new();
        let mut unreadable = false;
        for id in ids {
            match self.check_tab(id, None) {
                Some(task) => tasks.push(task),
                None => unreadable = true,
            }
        }
        if unreadable && attempt < MAX_RETRIES {
            tasks.push(retry(changed.to_path_buf(), attempt + 1));
        }
        Task::batch(tasks)
    }

    pub(super) fn check_tab(&mut self, id: TabId, measured: Option<Top>) -> Option<Task<Message>> {
        let shown = self.is_shown(id);
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id)?;
        let path = tab.path().to_path_buf();
        let Some(loaded) = tab.content.loaded_mut() else {
            return Some(if path.exists() {
                self.reload_tab(id)
            } else {
                Task::none()
            });
        };
        match watch::react(&path, loaded.base, loaded.editor.is_modified()) {
            Ok(Reaction::Ignore) => Some(Task::none()),
            Ok(Reaction::Reload(text)) => {
                if shown && measured.is_none() {
                    return Some(loaded.page.measure().collect().map(move |layouts| {
                        Message::Watch(Event::Measured(id, layouts.into_iter().next()))
                    }));
                }
                let top = measured.unwrap_or_else(|| {
                    tab.history
                        .current()
                        .position
                        .map(|position| (position.block, position.within))
                });
                self.status = Some(
                    Outside::Reloaded {
                        path: path.display().to_string(),
                    }
                    .into(),
                );
                Some(self.reload_in_place(id, text, top))
            }
            Ok(Reaction::Conflict) => {
                if loaded.prompt.is_none() {
                    loaded.prompt = Some(Prompt::SaveConflict { closing: false });
                    self.status = Some(
                        Outside::Unsaved {
                            path: path.display().to_string(),
                        }
                        .into(),
                    );
                }
                Some(Task::none())
            }
            Ok(Reaction::Missing) => Some(match self.moved_away(id, &path) {
                Some(to) => Task::batch([self.check(&to, 0), retry(to, 1)]),
                None => self.vanished(id, &path),
            }),
            Err(WatchError::InvalidUtf8 { .. }) => Some(self.reload_tab(id)),
            Err(_) => None,
        }
    }

    fn vanished(&mut self, id: TabId, path: &Path) -> Task<Message> {
        let Some(loaded) = self.loaded(id) else {
            return Task::none();
        };
        if loaded.editor.is_modified() {
            loaded.draft_dirty = true;
            if let Err(error) = self.persist(id) {
                if let Some(loaded) = self.loaded(id) {
                    loaded.prompt = Some(Prompt::SaveMissing { closing: false });
                }
                self.status = Some(Outside::GoneWithoutDraft { error }.into());
                return Task::none();
            }
            self.status = Some(
                Outside::GoneWithDraft {
                    path: path.display().to_string(),
                }
                .into(),
            );
        }
        self.reload_tab(id)
    }

    pub(in crate::browser) fn reload_tab(&mut self, id: TabId) -> Task<Message> {
        let theme = self.theme();
        let serial = self.new_serial();
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return Task::none();
        };
        tab.reload(&theme, serial);
        self.recover(id);
        self.refresh_shown(id)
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
