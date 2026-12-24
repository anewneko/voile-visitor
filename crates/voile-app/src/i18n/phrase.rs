use std::fmt;
use std::sync::Arc;

use iced::widget::text::{Fragment, IntoFragment};
use voile_core::language::Localized;

use super::{language, shown};

#[derive(Clone)]
pub(crate) struct Phrase(Arc<dyn Fn() -> String + Send + Sync>);

impl Phrase {
    pub(super) fn message(message: impl fmt::Display + Send + Sync + 'static) -> Self {
        Self(Arc::new(move || message.to_string()))
    }

    pub(crate) fn pending(text: impl Into<String>) -> Self {
        Self::message(text.into())
    }
}

impl<E: Localized + Send + Sync + 'static> From<E> for Phrase {
    fn from(error: E) -> Self {
        Self(Arc::new(move || shown(error.localized(language()))))
    }
}

impl fmt::Display for Phrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&(self.0)())
    }
}

impl fmt::Debug for Phrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string())
    }
}

impl PartialEq for Phrase {
    fn eq(&self, other: &Self) -> bool {
        self.to_string() == other.to_string()
    }
}

impl<'a> IntoFragment<'a> for &Phrase {
    fn into_fragment(self) -> Fragment<'a> {
        Fragment::Owned(self.to_string())
    }
}
