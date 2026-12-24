use iced::widget::{Column, checkbox, column, container, row, text};
use iced::{Center, Element, Fill};
use voile_core::graph::{RepairOptions, Replacement};

use super::review::{Review, Row};
use super::view::{TEXT_SIZE, faded, label, listed, lost_target};
use super::{RepairMessage, repairing};
use crate::browser::Message;
use crate::browser::view::faded_text;

const NO_UNDO: &str = "會直接寫入檔案，無法用 Ctrl+Z 復原。";

pub(super) fn confirm_view<'a>(
    options: &'a RepairOptions,
    review: &'a Review,
) -> Element<'a, Message> {
    let plan = &review.plan;
    let chosen = match &plan.replacement {
        Replacement::Document(path) => plan
            .library
            .relative(path)
            .unwrap_or_else(|| path.display().to_string()),
        Replacement::Heading(anchor) => format!("#{anchor}"),
    };
    let target = lost_target(Some(&options.library), &options.target);
    let (documents, links, lost) = review.totals();
    let mut content = column![
        column![label(target), label(format!("改連到「{chosen}」"))].spacing(4),
        label(format!(
            "會更新 {documents} 份文件中的 {links} 個連結，只改連結目標，連結文字不變："
        )),
    ]
    .spacing(12);
    if review.rows.is_empty() {
        content = content.push(faded("沒有可以更新的文件。"));
    } else {
        let rows = review.rows.iter().enumerate().map(document_row);
        content = content.push(listed(rows.collect()));
    }
    if lost > 0 {
        content = content.push(label(format!(
            "新文件裡沒有其中 {lost} 個連結指定的標題，修復後還會列在「找不到標題」，可以再修一次。"
        )));
    }
    let warnings = review.warnings();
    if !warnings.is_empty() {
        content = content.push(notes("不會更新的部分", &warnings));
    }
    content.push(faded(NO_UNDO)).into()
}

fn document_row<'a>((index, item): (usize, &'a Row)) -> Element<'a, Message> {
    let edit = &item.edit;
    let title = edit.title.as_deref().unwrap_or(&edit.relative);
    let name = column![
        text(title).size(TEXT_SIZE),
        text(&edit.relative)
            .size(12)
            .wrapping(text::Wrapping::WordOrGlyph)
            .style(faded_text),
    ]
    .spacing(2);
    let pick = checkbox(item.include)
        .on_toggle(move |include| repairing(RepairMessage::Include(index, include)));
    let count = text(format!("{} 個連結", edit.edit.rewrite.count))
        .size(12)
        .style(faded_text);
    container(
        row![pick, container(name).width(Fill), count]
            .spacing(10)
            .align_y(Center),
    )
    .padding([6, 8])
    .into()
}

pub(super) fn create_view(options: &RepairOptions) -> Element<'_, Message> {
    let mut content = column![label("會建立這份空白文件：")].spacing(12);
    if let Some(Ok(creation)) = &options.creation {
        content = content.push(faded(creation.path.display().to_string()));
        if !creation.folders.is_empty() {
            let folders = creation
                .folders
                .iter()
                .map(|folder| faded(folder.display().to_string()));
            content = content.push(
                column![
                    label("這些資料夾還不存在，會一起建立："),
                    Column::with_children(folders).spacing(4),
                ]
                .spacing(6),
            );
        }
    }
    if options.anchored > 0 {
        content = content.push(label(format!(
            "有 {} 個連結指定了標題，空白文件還沒有那些標題，建立後會變成「找不到標題」。",
            options.anchored
        )));
    }
    content
        .push(faded("不會覆蓋既有的檔案。建立檔案無法用 Ctrl+Z 復原。"))
        .into()
}

pub(super) fn finished_view<'a>(summary: &'a str, lines: &[String]) -> Element<'a, Message> {
    column![label(summary), notes("沒有更新的部分", lines)]
        .spacing(12)
        .into()
}

fn notes<'a>(title: &'a str, lines: &[String]) -> Element<'a, Message> {
    let lines = lines.iter().map(|line| faded(format!("・{line}")));
    column![label(title), listed(lines.collect())]
        .spacing(6)
        .into()
}
