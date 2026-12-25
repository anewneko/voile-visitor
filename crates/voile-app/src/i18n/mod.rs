pub(crate) mod batch;
pub(crate) mod bookmarks;
pub(crate) mod common;
pub(crate) mod completion;
pub(crate) mod conflict;
pub(crate) mod create;
mod current;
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
pub(crate) mod outline;
mod phrase;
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
mod tests;

pub(crate) use current::{apply, language};
#[cfg(test)]
pub(crate) use current::{is_chinese, set_pseudo};
pub(crate) use list::{Clauses, Details, List, Quoted};
pub(crate) use phrase::Phrase;

use current::shown;
use voile_core::language::Language;

macro_rules! messages {
    ($(
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($item:ident $({ $($field:ident : $kind:ty),+ $(,)? })? => $text:literal),+ $(,)?
        }
    )+) => { $(
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis enum $name { $($item $({ $($field: $kind),+ })?),+ }

        impl $name {
            fn chinese(&self) -> String {
                match self { $(Self::$item $({ $($field),+ })? => format!($text)),+ }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                let text = match $crate::i18n::language() {
                    ::voile_core::language::Language::TraditionalChinese => self.chinese(),
                };
                f.write_str(&$crate::i18n::shown(text))
            }
        }

        impl From<$name> for $crate::i18n::Phrase {
            fn from(message: $name) -> Self {
                Self::message(message)
            }
        }

        impl<'a> ::iced::widget::text::IntoFragment<'a> for $name {
            fn into_fragment(self) -> ::iced::widget::text::Fragment<'a> {
                ::iced::widget::text::Fragment::Owned(self.to_string())
            }
        }

        #[cfg(test)]
        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                let shown = self.to_string();
                shown == *other
            }
        }
    )+ };
}
use messages;

pub(crate) fn native_name(language: Language) -> &'static str {
    match language {
        Language::TraditionalChinese => "繁體中文",
    }
}
