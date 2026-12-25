pub(crate) mod batch;
pub(crate) mod bookmarks;
pub(crate) mod common;
pub(crate) mod completion;
pub(crate) mod conflict;
pub(crate) mod create;
mod current;
mod declare;
pub(crate) mod delete;
pub(crate) mod editor;
pub(crate) mod find;
pub(crate) mod images;
pub(crate) mod library;
pub(crate) mod links;
mod list;
pub(crate) mod menu;
pub(crate) mod mode;
pub(crate) mod organize;
pub(crate) mod organize_plan;
pub(crate) mod outline;
mod phrase;
mod plural;
pub(crate) mod rename;
pub(crate) mod repair;
pub(crate) mod saving;
pub(crate) mod search;
pub(crate) mod settings;
pub(crate) mod shortcuts;
pub(crate) mod sidebar;
pub(crate) mod split;
pub(crate) mod tagging;
pub(crate) mod window;

#[cfg(test)]
mod pending;
#[cfg(test)]
mod tests;

pub(crate) use current::{apply, language};
#[cfg(test)]
pub(crate) use current::{is_chinese, set_pseudo};
pub(crate) use list::{Clauses, Details, List, Quoted};
pub(crate) use phrase::Phrase;

use current::shown;
use declare::messages;
use plural::counted;
use voile_core::language::Language;

pub(crate) fn native_name(language: Language) -> &'static str {
    match language {
        Language::TraditionalChinese => "繁體中文",
        Language::English => "English",
        Language::Japanese => "日本語",
    }
}
