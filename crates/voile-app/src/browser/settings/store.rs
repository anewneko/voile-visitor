use voile_core::language::LanguageChoice;
use voile_core::preferences::{PreferenceError, PreferenceStore, Preferences};

use crate::browser::Browser;
use crate::i18n::settings as words;
use crate::i18n::{self, Phrase};

pub(in crate::browser) fn apply_saved_language() {
    let saved = PreferenceStore::in_config_dir().and_then(|store| store.load().ok());
    i18n::apply(saved.unwrap_or_default().language);
}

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
                    Some(Phrase::from(words::Notice::FileSetAside {
                        path: aside.display().to_string(),
                    })),
                ),
                Err(_) => (Preferences::default(), None, Some(frozen(error))),
            },
            Err(error) => (Preferences::default(), None, Some(frozen(error))),
        };
        self.apply_language(preferences.language);
        self.preferences = preferences;
        self.preference_store = store;
        if self.status.is_none() {
            self.status = problem;
        }
    }

    pub(super) fn apply_language(&self, choice: LanguageChoice) {
        i18n::apply(choice);
        (self.follow_language)(i18n::language());
    }

    pub(super) fn save_preferences(&mut self) {
        let Some(store) = &self.preference_store else {
            return;
        };
        if let Err(error) = store.save(&self.preferences) {
            self.status = Some(
                words::Notice::SaveFailed {
                    error: error.into(),
                }
                .into(),
            );
        }
    }
}

fn frozen(error: PreferenceError) -> Phrase {
    words::Notice::FileUnreadable {
        error: error.into(),
    }
    .into()
}
