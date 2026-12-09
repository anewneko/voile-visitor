use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::same_path;

pub(crate) struct Debouncer {
    delay: Duration,
    max_wait: Duration,
    pending: Vec<PathBuf>,
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Debouncer {
    pub(crate) fn new(delay: Duration, max_wait: Duration) -> Self {
        Self {
            delay,
            max_wait: max_wait.max(delay),
            pending: Vec::new(),
            first: None,
            last: None,
        }
    }

    pub(crate) fn push(&mut self, path: PathBuf, now: Instant) {
        if !self.pending.iter().any(|known| same_path(known, &path)) {
            self.pending.push(path);
        }
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        let (first, last) = (self.first?, self.last?);
        Some((last + self.delay).min(first + self.max_wait))
    }

    pub(crate) fn take_due(&mut self, now: Instant) -> Option<Vec<PathBuf>> {
        if self.deadline()? > now {
            return None;
        }
        self.first = None;
        self.last = None;
        Some(std::mem::take(&mut self.pending))
    }
}
