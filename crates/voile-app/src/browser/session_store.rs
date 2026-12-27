use voile_core::session::SessionStore;

use super::drafting::{Stored, done};
use super::tab::TabId;
use super::{Browser, Message};
use crate::i18n::Phrase;
use crate::render::PageLayout;

impl Browser {
    pub(super) fn keep_session(&mut self, layouts: &[(TabId, PageLayout)]) {
        if self.session.store.is_none() {
            return;
        }
        if self.session.pinned.is_none() {
            for (id, layout) in layouts {
                self.remember(*id, Some(layout));
            }
        }
        let bytes = SessionStore::encode(&self.snapshot());
        if self.session.writing {
            self.session.next = Some(bytes);
        } else {
            self.write_session(bytes);
        }
    }

    fn write_session(&mut self, bytes: Vec<u8>) {
        if bytes == self.session.written {
            return;
        }
        let Some(store) = self.session.store.clone() else {
            return;
        };
        self.session.writing = true;
        let file = store.file().to_path_buf();
        let written = bytes.clone();
        let task = self.disk.write(
            &file,
            move || store.write(&bytes).map_err(Phrase::from),
            |result| Message::Stored(Stored::Session(written, done(result))),
        );
        self.defer(task);
    }

    pub(super) fn session_written(&mut self, bytes: Vec<u8>, result: Result<(), Phrase>) {
        self.session.writing = false;
        match result {
            Ok(()) => {
                self.session.written = bytes;
                self.session.failed = false;
            }
            Err(error) => {
                if !self.session.failed {
                    self.status = Some(error);
                }
                self.session.failed = true;
            }
        }
        if let Some(next) = self.session.next.take() {
            self.write_session(next);
        }
    }
}
