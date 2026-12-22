use std::path::Path;

use iced::widget::text::Wrapping;
use iced::widget::{Column, button, column, container, mouse_area, row, scrollable, text, tooltip};
use iced::{Center, Element, Fill, Font, Length, padding};
use voile_core::library::{Folder, LibraryEntry};
use voile_core::watch::same_path;

use super::{SIDEBAR_WIDTH, SidebarMessage};
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::tab::Tab;
use crate::browser::view::{BAR_TEXT_SIZE, faded_text, hint};
use crate::browser::{Browser, Message};
use crate::render;
use crate::theme;

const SIZE: f32 = 13.0;
const INDENT: f32 = 14.0;
const CARET_SIZE: f32 = 9.0;
const CARET_WIDTH: f32 = 14.0;
const TOGGLE_HINT: &str = "顯示或隱藏書庫檔案樹（Ctrl+B）";
const EMPTY: &str = "還沒有書庫。加入資料夾後，這裡會列出其中的 Markdown 文件。";

fn sidebar(message: SidebarMessage) -> Message {
    Message::Sidebar(message)
}

impl Browser {
    pub(in crate::browser) fn sidebar_button(&self) -> Element<'_, Message> {
        let style = if self.sidebar.is_shown() {
            theme::style::selected_button
        } else {
            theme::style::secondary_button
        };
        let toggle = button(text("檔案樹").size(BAR_TEXT_SIZE))
            .on_press(sidebar(SidebarMessage::Toggle))
            .padding([5, 10])
            .style(style);
        tooltip(toggle, hint(TOGGLE_HINT), tooltip::Position::Bottom).into()
    }

    pub(in crate::browser) fn sidebar_view(&self) -> Element<'_, Message> {
        let header = text("書庫")
            .size(SIZE)
            .font(render::ui_bold_font())
            .style(faded_text);
        let entries = self.libraries.entries();
        let body: Element<'_, Message> = if entries.is_empty() {
            self.empty_shelf()
        } else {
            let mut rows = Column::new().spacing(1);
            for entry in entries {
                rows = self.shelf_rows(rows, entry);
            }
            scrollable(rows.padding(padding::right(8)))
                .height(Fill)
                .into()
        };
        let panel = column![container(header).padding([0, 6]), body]
            .spacing(8)
            .padding(padding::top(12).left(8).bottom(8));
        row![
            container(panel).width(SIDEBAR_WIDTH).height(Fill),
            container(column![])
                .width(1)
                .height(Fill)
                .style(theme::style::divider),
        ]
        .into()
    }

    fn empty_shelf(&self) -> Element<'_, Message> {
        let add = button(text("新增書庫…").size(SIZE))
            .on_press_maybe(
                self.libraries
                    .can_add()
                    .then_some(Message::Library(LibraryMessage::Add)),
            )
            .padding([4, 12])
            .style(theme::style::primary_button);
        column![text(EMPTY).size(SIZE).style(faded_text), add]
            .spacing(10)
            .padding([0, 6])
            .into()
    }

    fn shelf_rows<'a>(
        &'a self,
        rows: Column<'a, Message>,
        entry: &'a LibraryEntry,
    ) -> Column<'a, Message> {
        let tree = self.sidebar.tree(entry.id());
        let open = tree
            .and_then(|tree| tree.as_ref().ok())
            .is_none_or(|tree| self.sidebar.is_open(tree, true));
        let caret = tree.and_then(|tree| tree.as_ref().ok()).map(|_| open);
        let rows = rows.push(folder_row(entry.name(), entry.root(), caret, 0, true));
        if !open {
            return rows;
        }
        match tree {
            Some(Ok(tree)) if tree.document_count() == 0 => {
                rows.push(note("沒有 Markdown 文件".to_owned(), 1))
            }
            Some(Ok(tree)) => self.folder_children(rows, tree, 1),
            Some(Err(_)) | None => rows.push(note(self.shelf_status(entry), 1)),
        }
    }

    fn shelf_status(&self, entry: &LibraryEntry) -> String {
        match self.libraries.status(entry.id()) {
            Status::Opening => "讀取索引中…".to_owned(),
            Status::Scanning { done, total } => format!("掃描中 {done}／{total}"),
            Status::Ready { .. } => "整理清單中…".to_owned(),
            Status::Unavailable { reason, .. } | Status::Failed(reason) => reason.clone(),
        }
    }

    fn folder_children<'a>(
        &'a self,
        mut rows: Column<'a, Message>,
        folder: &'a Folder,
        depth: u16,
    ) -> Column<'a, Message> {
        for child in &folder.folders {
            let open = self.sidebar.is_open(child, false);
            rows = rows.push(folder_row(
                child.name.clone(),
                &child.path,
                Some(open),
                depth,
                false,
            ));
            if open {
                rows = self.folder_children(rows, child, depth + 1);
            }
        }
        let current = self.active_document().map(Tab::path);
        for document in &folder.documents {
            let selected = current.is_some_and(|path| same_path(path, &document.path));
            rows = rows.push(document_row(
                &document.name,
                &document.path,
                depth,
                selected,
            ));
        }
        rows
    }
}

fn indent(depth: u16) -> f32 {
    f32::from(depth) * INDENT
}

fn label<'a>(name: impl text::IntoFragment<'a>, font: Font) -> Element<'a, Message> {
    container(text(name).size(SIZE).font(font).wrapping(Wrapping::None))
        .width(Fill)
        .clip(true)
        .into()
}

fn folder_row<'a>(
    name: String,
    path: &Path,
    open: Option<bool>,
    depth: u16,
    root: bool,
) -> Element<'a, Message> {
    let caret = match open {
        Some(true) => "▼",
        Some(false) => "▶",
        None => "",
    };
    let font = if root {
        render::ui_bold_font()
    } else {
        render::ui_font()
    };
    let content = row![
        container(text(caret).size(CARET_SIZE)).width(CARET_WIDTH),
        label(name, font),
    ]
    .align_y(Center);
    button(content)
        .on_press_maybe(open.map(|_| sidebar(SidebarMessage::Expand(path.to_path_buf()))))
        .width(Fill)
        .padding(padding::left(4.0 + indent(depth)).right(4).top(3).bottom(3))
        .style(theme::style::text_button)
        .into()
}

fn document_row<'a>(
    name: &'a str,
    path: &Path,
    depth: u16,
    selected: bool,
) -> Element<'a, Message> {
    let (font, style): (Font, fn(&iced::Theme, button::Status) -> button::Style) = if selected {
        (render::ui_bold_font(), theme::style::selected_row)
    } else {
        (render::ui_font(), theme::style::text_button)
    };
    let content = row![
        container(text("")).width(Length::Fixed(CARET_WIDTH)),
        label(name, font),
    ]
    .align_y(Center);
    let item = button(content)
        .on_press(sidebar(SidebarMessage::Open(path.to_path_buf())))
        .width(Fill)
        .padding(padding::left(4.0 + indent(depth)).right(4).top(3).bottom(3))
        .style(style);
    mouse_area(item)
        .on_middle_press(sidebar(SidebarMessage::OpenInBackground(
            path.to_path_buf(),
        )))
        .into()
}

fn note<'a>(message: String, depth: u16) -> Element<'a, Message> {
    container(text(message).size(12).style(faded_text))
        .padding(
            padding::left(4.0 + CARET_WIDTH + indent(depth))
                .top(2)
                .bottom(2),
        )
        .into()
}
