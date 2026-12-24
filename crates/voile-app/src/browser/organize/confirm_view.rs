use std::path::Path;

use iced::Element;
use iced::widget::{Column, column, row, text};
use voile_core::organize::{Operation, Reorganization, Role, Warning};

use super::form::Organize;
use super::view::{TEXT_SIZE, action, heading, label};
use super::{OrganizeMessage, organizing};
use crate::browser::Message;
use crate::browser::view::faded_text;

pub(super) fn confirm<'a>(
    organize: &'a Organize,
    plan: &'a Reorganization,
) -> Element<'a, Message> {
    let shown = |path: &Path| {
        path.strip_prefix(&organize.root).map_or_else(
            |_| path.display().to_string(),
            |relative| relative.to_string_lossy().replace('\\', "/"),
        )
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for change in &plan.changes {
        let what = match change.role {
            Role::Created => "建立".to_owned(),
            Role::Receives(blocks) => format!("移入 {blocks} 個區塊"),
            Role::Gives(blocks) => format!("移出 {blocks} 個區塊"),
            Role::Lists(sections) => format!("{sections} 節換成連到新文件的清單"),
            Role::Absorbs(documents) => format!("併入 {documents} 份文件"),
            Role::Redirect => "內容換成轉址".to_owned(),
            Role::Deleted => "移到資源回收筒".to_owned(),
        };
        let rewritten = if change.links > 0 {
            format!("，改 {} 個連結", change.links)
        } else {
            String::new()
        };
        rows.push(label(format!(
            "・{}：{what}{rewritten}",
            shown(&change.path)
        )));
    }
    for edit in &plan.others {
        rows.push(label(format!(
            "・{}：改 {} 個連結",
            shown(&edit.path),
            edit.rewrite.count
        )));
    }
    let (link_total, document_total) = plan.link_totals();
    let mut notes: Vec<Element<'a, Message>> = plan
        .warnings
        .iter()
        .map(|warning| label(warning_text(warning, &shown)))
        .collect();
    notes.extend(
        plan.unreadable.iter().map(|(path, reason)| {
            label(format!("・無法讀取、不會更新：{}（{reason}）", shown(path)))
        }),
    );
    let verb = match plan.operation {
        Operation::Move { .. } => "搬移",
        Operation::Split { .. } => "拆分",
        Operation::Merge { .. } => "合併",
    };
    let mut body = column![
        heading("會改動這些檔案"),
        Column::with_children(rows).spacing(4),
    ]
    .spacing(10);
    if link_total > 0 {
        body = body.push(label(format!(
            "總計更新 {document_total} 份文件中的 {link_total} 個連結。"
        )));
    }
    if !notes.is_empty() {
        body = body
            .push(heading("請注意"))
            .push(Column::with_children(notes).spacing(4));
    }
    body.push(
        text("這個操作無法用 Ctrl+Z 復原；已開分頁的復原紀錄會因重新載入而清掉。")
            .size(TEXT_SIZE)
            .style(faded_text),
    )
    .push(
        row![
            action(verb, Some(organizing(OrganizeMessage::Run)), true),
            action("返回", Some(organizing(OrganizeMessage::Back)), false),
            action("取消", Some(Message::CloseDialog), false),
        ]
        .spacing(8),
    )
    .into()
}

fn warning_text(warning: &Warning, shown: &impl Fn(&Path) -> String) -> String {
    match warning {
        Warning::Dangling { path, labels } => {
            let labels: Vec<String> = labels.iter().map(|label| format!("[{label}]")).collect();
            format!(
                "・被搬走的段落用到 {} 的定義，但定義留在 {}（不會自動處理）",
                labels.join("、"),
                shown(path)
            )
        }
        Warning::DroppedFields { path, fields } => format!(
            "・{} 的 frontmatter 欄位 {} 會被捨棄（標籤會併入第一份）",
            shown(path),
            fields.join("、")
        ),
        Warning::TagsNotMerged { reason } => format!("・標籤無法併入第一份文件：{reason}"),
        Warning::LowestLevel { path } => {
            format!("・{} 有六級標題，下移後仍是六級", shown(path))
        }
        Warning::UnknownAnchors { path, dests } => format!(
            "・{} 的連結 {} 找不到對應的標題，只更新路徑",
            shown(path),
            dests.join("、")
        ),
    }
}
