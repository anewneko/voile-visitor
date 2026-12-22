use voile_core::preferences::{PreferenceError, PreferenceStore, Preferences};

use crate::browser::Browser;

impl Browser {
    pub(in crate::browser) fn load_preferences(&mut self) {
        if let Some(store) = PreferenceStore::in_config_dir() {
            self.open_preferences(store);
        }
    }

    pub(in crate::browser) fn open_preferences(&mut self, store: PreferenceStore) {
        let (preferences, store, problem) = match store.load() {
            Ok(preferences) => (preferences, Some(store), None),
            Err(error @ PreferenceError::Corrupt { .. }) => match store.set_aside() {
                Ok(aside) => (
                    Preferences::default(),
                    Some(store),
                    Some(format!(
                        "偏好設定檔已損毀，已改名為 {} 保留，並改用預設值。",
                        aside.display()
                    )),
                ),
                Err(_) => (Preferences::default(), None, Some(frozen(&error))),
            },
            Err(error) => (Preferences::default(), None, Some(frozen(&error))),
        };
        self.preferences = preferences;
        self.preference_store = store;
        if self.status.is_none() {
            self.status = problem;
        }
    }

    pub(super) fn save_preferences(&mut self) {
        let Some(store) = &self.preference_store else {
            return;
        };
        if let Err(error) = store.save(&self.preferences) {
            self.status = Some(format!("無法寫入偏好設定：{error}"));
        }
    }
}

fn frozen(error: &PreferenceError) -> String {
    format!("偏好設定無法讀取，這次改用預設值、不會寫入：{error}")
}
