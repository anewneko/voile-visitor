use std::time::Duration;

use iced::Task;

use super::timer::after;
use super::{Browser, Message};
use crate::i18n::Phrase;

const STATUS_DELAY: Duration = Duration::from_secs(6);

pub(super) struct StatusTimer {
    pub(super) delay: Option<Duration>,
    serial: u64,
    armed: bool,
}

impl Default for StatusTimer {
    fn default() -> Self {
        Self {
            delay: Some(STATUS_DELAY),
            serial: 0,
            armed: false,
        }
    }
}

impl Browser {
    pub(super) fn track_status(&mut self, before: Option<&Phrase>) -> Task<Message> {
        let timer = &mut self.status_timer;
        if self.status.as_ref() != before {
            timer.serial += 1;
            timer.armed = false;
        }
        if self.status.is_none() || timer.armed {
            return Task::none();
        }
        let Some(delay) = timer.delay else {
            return Task::none();
        };
        timer.armed = true;
        after(delay, Message::StatusExpired(timer.serial))
    }

    pub(super) fn expire_status(&mut self, serial: u64) {
        if serial == self.status_timer.serial && !self.exit_blocked {
            self.status = None;
        }
    }
}
