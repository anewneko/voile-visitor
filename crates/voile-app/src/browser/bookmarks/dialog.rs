use iced::Task;

use super::Pane;
use crate::browser::dialog::Dialog;
use crate::browser::{Browser, Message};

impl Browser {
    pub(super) fn open_bookmark_dialog(&mut self, pane: Pane) -> Task<Message> {
        if self.is_showing(&Dialog::Bookmarks) && self.bookmarks.pane == pane {
            return self.close_dialog();
        }
        self.show_pane(pane);
        self.show_dialog(Dialog::Bookmarks)
    }
}
