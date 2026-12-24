mod about;
mod keys;
mod remote;
mod store;
mod view;

#[cfg(test)]
mod tests;

use iced::Task;
use voile_core::preferences::RemoteImages;

use super::dialog::Dialog;
use super::{Browser, Message};
use crate::images::{cache_size, clear_cache};

use about::REPOSITORY;
#[cfg(test)]
pub(super) use about::REPOSITORY_ID;
pub(super) use about::TAGLINE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Appearance,
    Images,
    Keys,
    About,
}

impl Section {
    pub(crate) const ALL: [Self; 4] = [Self::Appearance, Self::Images, Self::Keys, Self::About];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Appearance => "外觀",
            Self::Images => "網路圖片",
            Self::Keys => "快捷鍵",
            Self::About => "關於",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CacheSize {
    Unavailable,
    Measuring,
    Known(u64),
    Clearing,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    pub(crate) section: Section,
    pub(crate) host: String,
    pub(crate) host_error: Option<String>,
    pub(crate) cache: CacheSize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SettingsMessage {
    Open(Section),
    Toggle(Section),
    Show(Section),
    Dark(bool),
    RemoteImages(RemoteImages),
    HostChanged(String),
    AddHost,
    RemoveHost(String),
    TrustHost(String),
    ClearCache,
    CacheMeasured(u64),
    CacheCleared(u64),
    OpenRepository,
}

impl Browser {
    pub(super) fn settings(&mut self, message: SettingsMessage) -> Task<Message> {
        match message {
            SettingsMessage::Open(section) => self.open_settings(section),
            SettingsMessage::Toggle(section) => match self.settings_state() {
                Some(open) if section == Section::Appearance || open.section == section => {
                    self.close_dialog()
                }
                _ => self.open_settings(section),
            },
            SettingsMessage::Show(section) => {
                if let Some(settings) = self.settings_state_mut() {
                    settings.section = section;
                }
                Task::none()
            }
            SettingsMessage::HostChanged(host) => {
                if let Some(settings) = self.settings_state_mut() {
                    settings.host = host;
                    settings.host_error = None;
                }
                Task::none()
            }
            SettingsMessage::Dark(dark) if dark != self.dark => self.dispatch(Message::ToggleTheme),
            SettingsMessage::RemoteImages(policy) if policy != self.preferences.remote_images => {
                self.preferences.remote_images = policy;
                self.preferences_changed()
            }
            SettingsMessage::Dark(_) | SettingsMessage::RemoteImages(_) => Task::none(),
            SettingsMessage::AddHost => self.add_host(),
            SettingsMessage::RemoveHost(host) => {
                if self.preferences.distrust(&host) {
                    self.save_preferences();
                }
                Task::none()
            }
            SettingsMessage::TrustHost(host) => self.trust_host(&host),
            SettingsMessage::ClearCache => self.clear_cache(),
            SettingsMessage::CacheMeasured(size) => {
                self.set_cache_size(CacheSize::Known(size));
                Task::none()
            }
            SettingsMessage::CacheCleared(size) => {
                self.set_cache_size(CacheSize::Known(size));
                self.status = Some("已清除圖片快取".to_owned());
                Task::none()
            }
            SettingsMessage::OpenRepository => self.open_external(REPOSITORY.to_owned()),
        }
    }

    fn open_settings(&mut self, section: Section) -> Task<Message> {
        if let Some(settings) = self.settings_state_mut() {
            settings.section = section;
            return Task::none();
        }
        let cache = self.images.cache.clone();
        let settings = Settings {
            section,
            host: String::new(),
            host_error: None,
            cache: if cache.is_some() {
                CacheSize::Measuring
            } else {
                CacheSize::Unavailable
            },
        };
        let opened = self.show_dialog(Dialog::Settings(settings));
        let Some(cache) = cache else {
            return opened;
        };
        let measured = Task::perform(cache_size(cache), |size| {
            Message::Settings(SettingsMessage::CacheMeasured(size))
        });
        Task::batch([opened, measured])
    }

    pub(super) fn settings_state(&self) -> Option<&Settings> {
        match self.dialog.as_ref() {
            Some(Dialog::Settings(settings)) => Some(settings),
            _ => None,
        }
    }

    fn settings_state_mut(&mut self) -> Option<&mut Settings> {
        match self.dialog.as_mut() {
            Some(Dialog::Settings(settings)) => Some(settings),
            _ => None,
        }
    }

    fn set_cache_size(&mut self, size: CacheSize) {
        if let Some(settings) = self.settings_state_mut() {
            settings.cache = size;
        }
    }

    fn add_host(&mut self) -> Task<Message> {
        let Some(settings) = self.settings_state_mut() else {
            return Task::none();
        };
        let input = std::mem::take(&mut settings.host);
        match self.preferences.trust(&input) {
            Ok(_) => self.preferences_changed(),
            Err(error) => {
                if let Some(settings) = self.settings_state_mut() {
                    settings.host = input;
                    settings.host_error = Some(error.to_string());
                }
                Task::none()
            }
        }
    }

    fn trust_host(&mut self, host: &str) -> Task<Message> {
        match self.preferences.trust(host) {
            Ok(host) => {
                self.status = Some(format!(
                    "已信任 {host}，這個網域的網路圖片之後會直接載入（可在設定中移除）"
                ));
                self.preferences_changed()
            }
            Err(error) => {
                self.status = Some(error.to_string());
                Task::none()
            }
        }
    }

    fn preferences_changed(&mut self) -> Task<Message> {
        self.save_preferences();
        self.reconsider_images()
    }

    fn clear_cache(&mut self) -> Task<Message> {
        let Some(cache) = self.images.cache.clone() else {
            return Task::none();
        };
        self.set_cache_size(CacheSize::Clearing);
        Task::perform(clear_cache(cache), |size| {
            Message::Settings(SettingsMessage::CacheCleared(size))
        })
    }
}
