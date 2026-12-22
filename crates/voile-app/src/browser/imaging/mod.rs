mod consent;
mod view;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use iced::futures::channel::mpsc;
use iced::futures::{Stream, StreamExt};
use iced::{Subscription, Task};
use voile_core::preferences::Preferences;
use voile_core::watch::{Depth, Watcher, same_path};

use super::tab::{Tab, TabId};
use super::{Browser, Go, Message};
use crate::images::{self, DiskCache, Fetch, ImageKey};
use crate::render::{PageLayout, Picture};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ImageMessage {
    Loaded(ImageKey, Picture),
    Measured(TabId, Option<PageLayout>),
    Changed(Vec<PathBuf>),
    LoadAll,
}

pub(crate) struct Images {
    store: HashMap<ImageKey, Picture>,
    pending: HashSet<ImageKey>,
    refresh: HashSet<ImageKey>,
    users: HashMap<ImageKey, Vec<(TabId, String)>>,
    synced: HashMap<TabId, u64>,
    arrived: Vec<(ImageKey, Picture)>,
    measuring: bool,
    allowed: HashSet<ImageKey>,
    allowed_documents: HashSet<PathBuf>,
    pub(in crate::browser) cache: Option<DiskCache>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            store: HashMap::new(),
            pending: HashSet::new(),
            refresh: HashSet::new(),
            users: HashMap::new(),
            synced: HashMap::new(),
            arrived: Vec::new(),
            measuring: false,
            allowed: HashSet::new(),
            allowed_documents: HashSet::new(),
            cache: DiskCache::in_config_dir(),
        }
    }
}

impl Browser {
    pub(super) fn before_images(&mut self, message: &Message) {
        if !matches!(message, Message::Go(Go::Reload)) {
            return;
        }
        let Some(active) = self.active else {
            return;
        };
        let keys: Vec<ImageKey> = self
            .images
            .users
            .iter()
            .filter(|(_, users)| users.iter().any(|(tab, _)| *tab == active))
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.images.store.remove(&key);
            if matches!(key, ImageKey::Remote(_)) {
                self.images.refresh.insert(key);
            }
        }
        self.images.synced.remove(&active);
    }

    pub(super) fn sync_images(&mut self) -> Task<Message> {
        let live: HashSet<TabId> = self.tabs.iter().map(|tab| tab.id).collect();
        self.images.synced.retain(|id, _| live.contains(id));
        let mut requests = Vec::new();
        for index in 0..self.tabs.len() {
            let tab = &self.tabs[index];
            let Some(revision) = tab.content.loaded().map(|loaded| loaded.page.revision()) else {
                continue;
            };
            if self.images.synced.get(&tab.id) == Some(&revision) {
                continue;
            }
            let id = tab.id;
            let root = self.library_root(tab);
            let images = &mut self.images;
            images.synced.insert(id, revision);
            for users in images.users.values_mut() {
                users.retain(|(tab, _)| *tab != id);
            }
            let tab = &mut self.tabs[index];
            let base = tab.base_dir();
            let allow_all = images.allowed_documents.contains(tab.path());
            let Some(loaded) = tab.content.loaded_mut() else {
                continue;
            };
            let sources: Vec<String> = loaded
                .page
                .image_sources()
                .into_iter()
                .map(str::to_owned)
                .collect();
            for src in sources {
                let key = match images::resolve(&src, &base, root.as_deref()) {
                    Ok(key) => key,
                    Err(reason) => {
                        loaded.page.set_picture(&src, Picture::Failed(reason));
                        continue;
                    }
                };
                images
                    .users
                    .entry(key.clone())
                    .or_default()
                    .push((id, src.clone()));
                if allow_all && matches!(key, ImageKey::Remote(_)) {
                    images.allowed.insert(key.clone());
                }
                if allows(images, &self.preferences, &key)
                    && images.store.get(&key) == Some(&Picture::Blocked)
                {
                    images.store.remove(&key);
                }
                if let Some(picture) = images.store.get(&key) {
                    loaded.page.set_picture(&src, picture.clone());
                    continue;
                }
                if loaded.page.picture(&src).is_none() {
                    loaded.page.set_picture(&src, Picture::Loading);
                }
                if images.pending.insert(key.clone()) {
                    requests.push(key);
                }
            }
        }
        self.images.users.retain(|key, users| {
            users.retain(|(tab, _)| live.contains(tab));
            !users.is_empty() || self.images.pending.contains(key)
        });
        let users = &self.images.users;
        self.images.store.retain(|key, _| users.contains_key(key));
        Task::batch(requests.into_iter().map(|key| self.request(key)))
    }

    fn request(&mut self, key: ImageKey) -> Task<Message> {
        let refresh = self.images.refresh.remove(&key);
        let fetch = match (&key, allows(&self.images, &self.preferences, &key), refresh) {
            (ImageKey::Remote(_), false, _) => Fetch::CacheOnly,
            (_, _, true) => Fetch::Refresh,
            _ => Fetch::Network,
        };
        let message_key = key.clone();
        let cache = self.images.cache.clone();
        Task::perform(
            images::load_in_background(key, fetch, cache),
            move |picture| Message::Images(ImageMessage::Loaded(message_key.clone(), picture)),
        )
    }

    pub(in crate::browser) fn library_root(&self, tab: &Tab) -> Option<PathBuf> {
        self.libraries
            .registry()
            .and_then(|registry| registry.library_of(tab.path()))
            .map(|entry| entry.root().to_path_buf())
    }

    pub(super) fn imaging(&mut self, message: ImageMessage) -> Task<Message> {
        match message {
            ImageMessage::Loaded(key, picture) => {
                self.images.pending.remove(&key);
                if picture == Picture::Blocked && allows(&self.images, &self.preferences, &key) {
                    self.images.pending.insert(key.clone());
                    return self.request(key);
                }
                self.images.store.insert(key.clone(), picture.clone());
                self.images.arrived.push((key, picture));
                self.anchor_then_apply()
            }
            ImageMessage::Measured(id, layout) => {
                self.images.measuring = false;
                self.apply_arrived();
                let top = layout.as_ref().and_then(PageLayout::top_block);
                match (self.active == Some(id), top, self.active_tab()) {
                    (true, Some((index, within)), Some(tab)) => {
                        tab.content.loaded().map_or_else(Task::none, |loaded| {
                            loaded.page.scroll_to_block(index, within)
                        })
                    }
                    _ => Task::none(),
                }
            }
            ImageMessage::LoadAll => self.load_all_images(),
            ImageMessage::Changed(paths) => {
                let changed: Vec<ImageKey> = self
                    .images
                    .users
                    .keys()
                    .filter(|key| {
                        key.local()
                            .is_some_and(|file| paths.iter().any(|path| same_path(path, file)))
                    })
                    .cloned()
                    .collect();
                let mut tasks = Vec::new();
                for key in changed {
                    self.images.store.remove(&key);
                    if self.images.pending.insert(key.clone()) {
                        tasks.push(self.request(key));
                    }
                }
                Task::batch(tasks)
            }
        }
    }

    fn anchor_then_apply(&mut self) -> Task<Message> {
        let active = self.active;
        let shows_active = self.images.arrived.iter().any(|(key, _)| {
            self.images
                .users
                .get(key)
                .is_some_and(|users| users.iter().any(|(tab, _)| Some(*tab) == active))
        });
        let page = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .map(|loaded| loaded.page.measure());
        let (true, Some(measure), Some(id)) = (shows_active, page, active) else {
            self.apply_arrived();
            return Task::none();
        };
        if self.images.measuring {
            return Task::none();
        }
        self.images.measuring = true;
        measure.collect().map(move |layouts| {
            Message::Images(ImageMessage::Measured(id, layouts.into_iter().next()))
        })
    }

    fn apply_arrived(&mut self) {
        for (key, picture) in std::mem::take(&mut self.images.arrived) {
            let Some(users) = self.images.users.get(&key) else {
                continue;
            };
            for (id, src) in users {
                if let Some(loaded) = self
                    .tabs
                    .iter_mut()
                    .find(|tab| tab.id == *id)
                    .and_then(|tab| tab.content.loaded_mut())
                {
                    loaded.page.set_picture(src, picture.clone());
                }
            }
        }
    }

    pub(super) fn image_subscription(&self) -> Subscription<Message> {
        let folders: BTreeSet<PathBuf> = self
            .images
            .users
            .keys()
            .filter_map(ImageKey::local)
            .filter_map(Path::parent)
            .map(Path::to_path_buf)
            .collect();
        Subscription::batch(
            folders
                .into_iter()
                .map(|folder| Subscription::run_with(folder, watch_images)),
        )
        .map(Message::Images)
    }
}

fn allows(images: &Images, preferences: &Preferences, key: &ImageKey) -> bool {
    images.allowed.contains(key)
        || matches!(key, ImageKey::Remote(url) if preferences.allows_image(url))
}

#[expect(
    clippy::ptr_arg,
    reason = "Subscription::run_with 的建構函式必須是 fn(&D)，D 是訂閱的識別資料"
)]
fn watch_images(folder: &PathBuf) -> impl Stream<Item = ImageMessage> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let watcher = Watcher::new(folder, Depth::Shallow, move |paths| {
        let _ = sender.unbounded_send(paths);
    })
    .ok();
    receiver.map(move |paths| {
        let _alive = &watcher;
        ImageMessage::Changed(paths)
    })
}
