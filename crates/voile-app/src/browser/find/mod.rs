mod update;
mod view;

#[cfg(test)]
mod tests;

use iced::widget::Id;

use crate::i18n::find::Find;
use crate::render::MarkTarget;

pub(in crate::browser) use view::{half_panel, panel};

const PREFILL_LIMIT: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FindMessage {
    Open,
    Origin(Option<usize>),
    Changed(String),
    Submitted,
    Step { forward: bool },
    Close,
}

#[derive(Debug, Default)]
pub(crate) struct FindBar {
    pub(crate) open: bool,
    pub(crate) query: String,
    hits: Vec<MarkTarget>,
    current: Option<usize>,
    origin: usize,
    revision: Option<u64>,
}

impl FindBar {
    pub(crate) fn terms(&self) -> Vec<String> {
        if self.query.is_empty() {
            Vec::new()
        } else {
            vec![self.query.clone()]
        }
    }

    pub(crate) fn total(&self) -> usize {
        self.hits.len()
    }

    #[cfg(test)]
    pub(crate) fn position(&self) -> Option<usize> {
        self.current
    }

    pub(crate) fn current_target(&self) -> Option<MarkTarget> {
        self.hits.get(self.current?).copied()
    }

    pub(crate) fn label(&self) -> Option<Find> {
        if self.query.is_empty() {
            return None;
        }
        Some(match self.current {
            Some(index) if !self.hits.is_empty() => Find::Position {
                current: index + 1,
                total: self.hits.len(),
            },
            _ => Find::Nothing,
        })
    }

    pub(in crate::browser) fn hide(&mut self) {
        self.open = false;
        self.hits.clear();
        self.current = None;
        self.revision = None;
    }

    fn restart(&mut self, block: usize) {
        self.current = (!self.hits.is_empty()).then(|| {
            self.hits
                .iter()
                .position(|hit| hit.block >= block)
                .unwrap_or(0)
        });
    }

    fn keep_near(&mut self, hits: Vec<MarkTarget>, near: Option<MarkTarget>) {
        self.hits = hits;
        let Some(near) = near else {
            self.restart(self.origin);
            return;
        };
        self.current = (!self.hits.is_empty()).then(|| {
            self.hits
                .iter()
                .position(|hit| (hit.block, hit.nth) >= (near.block, near.nth))
                .unwrap_or(self.hits.len() - 1)
        });
    }

    fn step(&mut self, forward: bool) -> bool {
        let total = self.hits.len();
        if total == 0 {
            return false;
        }
        self.current = Some(match (self.current, forward) {
            (None, true) => 0,
            (None, false) => total - 1,
            (Some(index), true) => (index + 1) % total,
            (Some(index), false) => (index + total - 1) % total,
        });
        true
    }

    fn span(&self) -> Option<(usize, usize, usize)> {
        let target = self.current_target()?;
        let count = self
            .hits
            .iter()
            .filter(|hit| hit.block == target.block)
            .count();
        Some((target.block, target.nth, count))
    }
}

pub(crate) fn input_id() -> Id {
    half_input_id(true)
}

pub(in crate::browser) fn half_input_id(focused: bool) -> Id {
    Id::new(if focused {
        "browser-find"
    } else {
        "browser-find-other"
    })
}

fn prefill(selected: &str) -> Option<String> {
    let text = selected.trim();
    let single = !text.is_empty() && !text.contains(['\n', '\r', '\t']);
    (single && text.chars().count() <= PREFILL_LIMIT).then(|| text.to_owned())
}
