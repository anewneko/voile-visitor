use iced::Element;
use iced::widget::{column, container, row, text};
use voile_core::delete::{Contents, DeletePlan};

use super::{DeleteForm, DeleteMessage};
use crate::browser::Message;
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::rename::problem_text;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::view::faded_text;
use crate::theme::{self, Kind, Shape};

const TEXT_SIZE: f32 = 14.0;
const NOTE_SIZE: f32 = 13.0;
const EFFECT: &str = "會移到資源回收筒，需要時可以從那裡還原。";

pub(in crate::browser) fn delete_view(form: &DeleteForm) -> Element<'_, Message> {
    let (title, question) = match form.item {
        TreeItem::Document(_) => ("刪除文件", "要刪除文件"),
        TreeItem::Folder(_) => ("刪除資料夾", "要刪除資料夾"),
    };
    let folder = form.item.path().parent();
    let mut body = column![
        text(format!("{question}「{}」嗎？", form.item.name()))
            .size(TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph),
        column![
            text("位置").size(NOTE_SIZE).style(faded_text),
            text(folder.map_or_else(String::new, |folder| folder.display().to_string()))
                .size(TEXT_SIZE)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(4),
    ]
    .spacing(14);
    match &form.plan {
        Some(plan) => {
            for line in effects(plan) {
                body = body.push(text(line).size(TEXT_SIZE));
            }
        }
        None if form.problem.is_none() => {
            let note = text("正在查詢內容與連到它的文件…").size(NOTE_SIZE);
            body = body.push(note.style(faded_text));
        }
        None => {}
    }
    body = body.push(text(EFFECT).size(TEXT_SIZE).style(faded_text));
    if form.running {
        body = body.push(text("正在刪除…").size(NOTE_SIZE).style(faded_text));
    }
    if let Some(problem) = &form.problem {
        body = body.push(text(problem).size(NOTE_SIZE).style(problem_text));
    }
    let ready = form.plan.is_some() && !form.running;
    let actions = row![
        theme::button("移到資源回收筒", Shape::Medium, Kind::Danger)
            .on_press_maybe(ready.then_some(Message::Delete(DeleteMessage::Confirm))),
        theme::button("取消", Shape::Medium, Kind::Secondary).on_press(Message::CloseDialog),
    ]
    .spacing(8);
    let body = body.push(actions);
    frame(title, container(body).padding(24), DialogSize::Medium)
}

fn effects(plan: &DeletePlan) -> Vec<String> {
    let mut lines: Vec<String> = plan.contents.iter().map(inside).collect();
    match &plan.referrers {
        Ok(0) => {}
        Ok(count) if plan.contents.is_some() => lines.push(format!(
            "資料夾外有 {count} 份文件連到裡面，刪除後會變成斷鏈。"
        )),
        Ok(count) => lines.push(format!("{count} 份文件連到它，刪除後會變成斷鏈。")),
        Err(problem) => lines.push(format!("無法查詢有哪些文件連到它：{problem}")),
    }
    lines
}

fn inside(contents: &Contents) -> String {
    let found = match (contents.documents, contents.others) {
        (0, 0) => "裡面沒有檔案。".to_owned(),
        (documents, 0) => format!("裡面有 {documents} 份文件。"),
        (documents, others) => format!("裡面有 {documents} 份文件、{others} 個其他檔案。"),
    };
    if contents.incomplete {
        format!("{found}有些資料夾讀不到，實際可能更多。")
    } else {
        found
    }
}
