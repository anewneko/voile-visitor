use std::path::Path;

use iced::widget::{mouse_area, row, space, tooltip};
use iced::{Center, Element};

use super::{OutlineMessage, outlined};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::view::hint;
use crate::browser::{Browser, Message};
use crate::theme::{self, Kind, Shape};

const OUTLINE_HINT: &str = "大綱：列出這個資料夾（含子資料夾）所有文件的標題";

impl Browser {
    pub(in crate::browser) fn outline_entry<'a>(
        &self,
        item: Element<'a, Message>,
        folder: &Path,
    ) -> Element<'a, Message> {
        let shown: Element<'a, Message> = if self.sidebar.is_hovered(folder) {
            let open = theme::button("大綱", Shape::Small, Kind::Secondary)
                .on_press(outlined(OutlineMessage::Open(folder.to_path_buf())));
            tooltip(open, hint(OUTLINE_HINT), tooltip::Position::Right).into()
        } else {
            space::horizontal().width(0).into()
        };
        let hover =
            |entered| Message::Sidebar(SidebarMessage::Hover(folder.to_path_buf(), entered));
        mouse_area(row![item, shown].spacing(2).align_y(Center))
            .on_enter(hover(true))
            .on_exit(hover(false))
            .into()
    }
}
