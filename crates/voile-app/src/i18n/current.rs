use voile_core::language::LanguageChoice;

pub(crate) use store::language;
#[cfg(test)]
pub(crate) use store::set_pseudo;

pub(crate) fn apply(choice: LanguageChoice) {
    store::set_language(choice.resolve(store::system().as_deref()));
}

#[cfg(not(test))]
mod store {
    use std::sync::{PoisonError, RwLock};

    use voile_core::language::Language;

    static CURRENT: RwLock<Language> = RwLock::new(Language::FALLBACK);

    pub(crate) fn language() -> Language {
        *CURRENT.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn set_language(language: Language) {
        *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = language;
    }

    pub(super) fn system() -> Option<String> {
        sys_locale::get_locale()
    }
}

#[cfg(not(test))]
pub(super) fn shown(text: String) -> String {
    text
}

#[cfg(test)]
pub(super) fn shown(text: String) -> String {
    if store::is_pseudo() {
        text.replace(is_chinese, "¤")
    } else {
        text
    }
}

#[cfg(test)]
pub(crate) fn is_chinese(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
}

#[cfg(test)]
mod store {
    use std::cell::Cell;

    use voile_core::language::Language;

    thread_local! {
        static CURRENT: Cell<Language> = const { Cell::new(Language::TraditionalChinese) };
        static PSEUDO: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) fn language() -> Language {
        CURRENT.get()
    }

    pub(super) fn set_language(language: Language) {
        CURRENT.set(language);
    }

    #[expect(clippy::unnecessary_wraps, reason = "和正式版的 system 有相同的型別")]
    pub(super) fn system() -> Option<String> {
        Some(Language::TraditionalChinese.code().to_owned())
    }

    pub(crate) fn set_pseudo(on: bool) {
        PSEUDO.set(on);
    }

    pub(super) fn is_pseudo() -> bool {
        PSEUDO.get()
    }
}
