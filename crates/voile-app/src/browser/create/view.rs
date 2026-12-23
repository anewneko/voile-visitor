use iced::widget::{column, container, row, text, text_input};
use iced::{Element, Fill, Theme};

use super::{CreateForm, CreateMessage, NewKind, input_id};
use crate::browser::Message;
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::view::faded_text;
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;

pub(in crate::browser) fn create_view(form: &CreateForm) -> Element<'_, Message> {
    let (title, placeholder, note) = match form.kind {
        NewKind::Document => (
            "新增檔案",
            "檔案名稱",
            "沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
        ),
        NewKind::Folder => (
            "新增資料夾",
            "資料夾名稱",
            "只建立資料夾，不會開啟任何文件。",
        ),
    };
    let input = text_input(placeholder, &form.name)
        .id(input_id())
        .on_input(|name| Message::Create(CreateMessage::Name(name)))
        .on_submit(Message::Create(CreateMessage::Submit))
        .size(TEXT_SIZE)
        .padding([5, 8])
        .style(theme::style::input);
    let note = match &form.problem {
        Some(problem) => text(problem).style(problem_text),
        None => text(note).style(faded_text),
    };
    let actions = row![
        theme::button("建立", Shape::Medium, Kind::Primary)
            .on_press(Message::Create(CreateMessage::Submit)),
        theme::button("取消", Shape::Medium, Kind::Secondary).on_press(Message::CloseDialog),
    ]
    .spacing(8);
    let place = column![
        text("位置").size(NOTE_SIZE).style(faded_text),
        text(form.folder.display().to_string())
            .size(TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph),
    ]
    .spacing(4);
    let body = column![
        place,
        theme::focus_ring(input),
        note.size(NOTE_SIZE).width(Fill),
        actions,
    ]
    .spacing(14);
    frame(title, container(body).padding(24), DialogSize::Medium)
}

fn problem_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme::scheme(theme).danger),
    }
}
