mod adapt;
mod change;
mod display;
mod edit;
mod format;
mod geometry;
mod keys;
mod markup;
mod motion;
mod session;
mod spans;
mod state;
mod widget;

#[cfg(feature = "inline-spike")]
mod spike;

#[cfg(test)]
mod tests;

#[cfg(feature = "inline-spike")]
pub(crate) use spike::run;
pub(crate) use state::{Action, Format, Inline};
pub(crate) use widget::inline_editor;
