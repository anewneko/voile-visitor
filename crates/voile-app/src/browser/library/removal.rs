use iced::widget::{column, container, row, text};
use iced::{Element, Task};
use voile_core::library::{LibraryEntry, LibraryId};

use super::LibraryMessage;
use crate::browser::dialog::{Dialog, DialogSize, frame};
use crate::browser::view::faded_text;
use crate::browser::{Browser, Message};
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;
const EFFECT: &str = "只從書庫清單移除並刪除索引，資料夾裡的檔案不受影響。";

impl Browser {
    pub(super) fn ask_to_remove(&mut self, id: &LibraryId) -> Task<Message> {
        let registry = self.libraries.registry();
        match registry.and_then(|registry| registry.get(id)).cloned() {
            Some(library) => self.show_dialog(Dialog::RemoveLibrary(library)),
            None => Task::none(),
        }
    }
}

pub(in crate::browser) fn remove_view(library: &LibraryEntry) -> Element<'_, Message> {
    let remove = Message::Library(LibraryMessage::Remove(library.id().clone()));
    let actions = row![
        theme::button("移除", Shape::Medium, Kind::Primary).on_press(remove),
        theme::button("取消", Shape::Medium, Kind::Secondary).on_press(Message::CloseDialog),
    ]
    .spacing(8);
    let body = column![
        text(format!("要移除書庫「{}」嗎？", library.name())).size(TEXT_SIZE),
        text(library.root().display().to_string())
            .size(TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph),
        text(EFFECT).size(TEXT_SIZE).style(faded_text),
        actions,
    ]
    .spacing(14);
    frame("移除書庫", container(body).padding(24), DialogSize::Medium)
}
