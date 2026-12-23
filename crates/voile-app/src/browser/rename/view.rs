use iced::widget::{column, container, row, text, text_input};
use iced::{Element, Fill, Theme};

use super::{RENAMING, RenameForm, RenameMessage, Stage, input_id};
use crate::browser::Message;
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::links::Relocation;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::view::faded_text;
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;
const LISTED: usize = 5;

pub(in crate::browser) fn rename_view(form: &RenameForm) -> Element<'_, Message> {
    let (title, placeholder, note) = match form.item {
        TreeItem::Document(_) => (
            "重新命名文件",
            "檔案名稱",
            "連到它的連結會一起更新。沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
        ),
        TreeItem::Folder(_) => (
            "重新命名資料夾",
            "資料夾名稱",
            "裡面的檔案跟著資料夾走，指到裡面的連結與圖片會一起更新。",
        ),
    };
    let input = text_input(placeholder, &form.name)
        .id(input_id())
        .on_input(|name| Message::Rename(RenameMessage::Name(name)))
        .on_submit(Message::Rename(RenameMessage::Submit))
        .size(TEXT_SIZE)
        .padding([5, 8])
        .style(theme::style::input);
    let note: Element<'_, Message> = match (&form.problem, &form.stage) {
        (Some(problem), _) => text(problem).size(NOTE_SIZE).style(problem_text).into(),
        (None, Stage::Confirming(plan)) => effect(plan),
        (None, Stage::Planning(_)) => faded("正在找出要更新的連結…"),
        (None, Stage::Running) => faded("正在改名…"),
        (None, Stage::Naming) => faded(note),
    };
    let (label, action) = match form.stage {
        Stage::Confirming(_) => ("重新命名並更新連結", Some(RenameMessage::Confirm)),
        Stage::Naming => (RENAMING, Some(RenameMessage::Submit)),
        Stage::Planning(_) | Stage::Running => (RENAMING, None),
    };
    let actions = row![
        theme::button(label, Shape::Medium, Kind::Primary)
            .on_press_maybe(action.map(Message::Rename)),
        theme::button("取消", Shape::Medium, Kind::Secondary).on_press(Message::CloseDialog),
    ]
    .spacing(8);
    let folder = form.item.path().parent();
    let place = column![
        text("位置").size(NOTE_SIZE).style(faded_text),
        text(folder.map_or_else(String::new, |folder| folder.display().to_string()))
            .size(TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph),
    ]
    .spacing(4);
    let body = column![
        place,
        theme::focus_ring(input),
        container(note).width(Fill),
        actions,
    ]
    .spacing(14);
    frame(title, container(body).padding(24), DialogSize::Medium)
}

fn faded(note: &str) -> Element<'_, Message> {
    text(note).size(NOTE_SIZE).style(faded_text).into()
}

fn effect(plan: &Relocation) -> Element<'_, Message> {
    let (documents, links) = plan.totals();
    let mut notes = column![].spacing(6);
    if documents > 0 {
        let line = format!("會更新 {documents} 份文件中的 {links} 個連結。");
        notes = notes.push(text(line).size(TEXT_SIZE));
    }
    let unreadable = plan.unreadable();
    if !unreadable.is_empty() {
        let mut names: Vec<String> = unreadable
            .iter()
            .take(LISTED)
            .map(|(path, _)| path.display().to_string())
            .collect();
        if unreadable.len() > LISTED {
            names.push("…".to_owned());
        }
        let line = format!(
            "有 {} 份文件無法讀取，裡面的連結不會更新：{}",
            unreadable.len(),
            names.join("、")
        );
        notes = notes.push(
            text(line)
                .size(NOTE_SIZE)
                .wrapping(text::Wrapping::WordOrGlyph),
        );
    }
    notes.into()
}

pub(in crate::browser) fn problem_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme::scheme(theme).danger),
    }
}
