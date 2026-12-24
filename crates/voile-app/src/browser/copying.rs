use std::time::Duration;

use iced::{Task, clipboard};

use super::timer::after;
use super::{Browser, Message};
use crate::render::PieceKey;

const COPIED_DELAY: Duration = Duration::from_secs(2);

pub(super) struct CopiedTimer {
    pub(super) delay: Option<Duration>,
    pub(super) serial: u64,
}

impl Default for CopiedTimer {
    fn default() -> Self {
        Self {
            delay: Some(COPIED_DELAY),
            serial: 0,
        }
    }
}

impl Browser {
    pub(super) fn copy_code(&mut self, key: PieceKey) -> Task<Message> {
        let Some(text) = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .and_then(|loaded| loaded.page.piece_text(key))
        else {
            return Task::none();
        };
        self.mark_copied(Some(key));
        self.copied_timer.serial += 1;
        let serial = self.copied_timer.serial;
        let restore = self.copied_timer.delay.map_or_else(Task::none, |delay| {
            after(delay, Message::CopyExpired(serial))
        });
        Task::batch([clipboard::write(text), restore])
    }

    pub(super) fn expire_copied(&mut self, serial: u64) {
        if serial == self.copied_timer.serial {
            self.mark_copied(None);
        }
    }

    fn mark_copied(&mut self, key: Option<PieceKey>) {
        let active = self.active;
        for tab in &mut self.tabs {
            let copied = key.filter(|_| active == Some(tab.id));
            if let Some(loaded) = tab.content.loaded_mut() {
                loaded.page.set_copied(copied);
            }
        }
    }
}
