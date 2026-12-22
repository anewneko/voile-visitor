mod style;
mod view;

use voile_core::diff::{Diff, Merge};

use super::Prompt;

pub(super) use view::view;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Compare {
    pub(crate) merge: Merge,
    pub(crate) back: Prompt,
}

impl Compare {
    pub(crate) fn new(diff: Diff, back: Prompt) -> Self {
        Self {
            merge: Merge::new(diff),
            back,
        }
    }
}
