mod adapt;
mod caret;
mod change;
mod display;
mod edit;
mod format;
mod keys;
mod markup;
mod motion;
mod runs;
mod session;
mod state;
mod widget;

#[cfg(test)]
pub(super) mod tests;

pub(crate) use runs::Look;
#[cfg(test)]
pub(crate) use state::Format;
pub(crate) use state::{Action, Inline};
pub(crate) use widget::inline_editor;
