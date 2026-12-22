use iced::Task;

use crate::browser::dialog::Dialog;
use crate::browser::tab::Tab;
use crate::browser::{Browser, Message};

impl Browser {
    pub(in crate::browser) fn open_library_dialog(&mut self) -> Task<Message> {
        if self.is_showing(&Dialog::Library) {
            return self.close_dialog();
        }
        self.show_dialog(Dialog::Library)
    }

    pub(in crate::browser) fn active_document(&self) -> Option<&Tab> {
        self.active_tab().filter(|tab| tab.is_document())
    }
}
