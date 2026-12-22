use std::collections::BTreeSet;

use iced::Task;
use voile_core::preferences::host_of;

use super::super::{Browser, Message};
use crate::images::{self, ImageKey};
use crate::render::Picture;

impl Browser {
    pub(in crate::browser) fn load_image(&mut self, src: &str) -> Task<Message> {
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let root = self.library_root(tab);
        match images::resolve(src, &tab.base_dir(), root.as_deref()) {
            Ok(key @ ImageKey::Remote(_)) => self.allow_images(vec![key]),
            Ok(ImageKey::Local(_)) | Err(_) => Task::none(),
        }
    }

    pub(super) fn load_all_images(&mut self) -> Task<Message> {
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let (id, path) = (tab.id, tab.path().to_path_buf());
        self.images.allowed_documents.insert(path);
        let keys: Vec<ImageKey> = self
            .images
            .users
            .iter()
            .filter(|(key, users)| {
                matches!(key, ImageKey::Remote(_)) && users.iter().any(|(tab, _)| *tab == id)
            })
            .map(|(key, _)| key.clone())
            .collect();
        self.allow_images(keys)
    }

    fn allow_images(&mut self, keys: Vec<ImageKey>) -> Task<Message> {
        self.images.allowed.extend(keys.iter().cloned());
        self.unblock(keys)
    }

    pub(in crate::browser) fn reconsider_images(&mut self) -> Task<Message> {
        let keys: Vec<ImageKey> = self
            .images
            .users
            .keys()
            .filter(|key| super::allows(&self.images, &self.preferences, key))
            .cloned()
            .collect();
        self.unblock(keys)
    }

    pub(in crate::browser) fn blocked_hosts(&self) -> BTreeSet<String> {
        let Some(active) = self.active else {
            return BTreeSet::new();
        };
        self.images
            .users
            .iter()
            .filter(|(key, users)| {
                self.images.store.get(key) == Some(&Picture::Blocked)
                    && users.iter().any(|(tab, _)| *tab == active)
            })
            .filter_map(|(key, _)| match key {
                ImageKey::Remote(url) => host_of(url),
                ImageKey::Local(_) => None,
            })
            .collect()
    }

    fn unblock(&mut self, keys: Vec<ImageKey>) -> Task<Message> {
        let mut requests = Vec::new();
        for key in keys {
            if self.images.store.get(&key) != Some(&Picture::Blocked) {
                continue;
            }
            self.images.store.remove(&key);
            for (id, src) in self.images.users.get(&key).into_iter().flatten() {
                if let Some(loaded) = self
                    .tabs
                    .iter_mut()
                    .find(|tab| tab.id == *id)
                    .and_then(|tab| tab.content.loaded_mut())
                {
                    loaded.page.set_picture(src, Picture::Loading);
                }
            }
            if self.images.pending.insert(key.clone()) {
                requests.push(key);
            }
        }
        Task::batch(requests.into_iter().map(|key| self.request(key)))
    }
}
