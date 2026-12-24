use iced::widget::{Column, column, container, row, rule, scrollable, text};
use iced::{Center, Element, Fill, Shrink};
use voile_core::graph::{BrokenTarget, Candidates, DocumentCandidate, RepairOptions};
use voile_core::library::LibraryEntry;

use super::confirm::{confirm_view, create_view, finished_view};
use super::{RepairForm, RepairMessage, Stage, repairing};
use crate::browser::Message;
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::rename::problem_text;
use crate::browser::view::faded_text;
use crate::theme::{self, Kind, Shape};

pub(super) const TEXT_SIZE: f32 = 14.0;
pub(super) const NOTE_SIZE: f32 = 13.0;
const LIST_HEIGHT: f32 = 280.0;
const NO_DOCUMENTS: &str = "書庫裡沒有檔名相同或相近的文件。要改連到別的檔案，請直接編輯連結。";
const NO_HEADINGS: &str = "這份文件裡沒有相近的標題。要改連到別的標題，請直接編輯連結。";

pub(in crate::browser) fn repair_view(form: &RepairForm) -> Element<'_, Message> {
    let mut body = column![].spacing(14);
    body = match (&form.stage, &form.options) {
        (_, None) => body.push(label(lost_target(None, &form.target))),
        (Stage::Choosing, Some(options)) => body.push(choose(options, form.busy.is_none())),
        (Stage::Confirming(review), Some(options)) => body.push(confirm_view(options, review)),
        (Stage::Creating, Some(options)) => body.push(create_view(options)),
        (Stage::Finished { summary, notes }, Some(_)) => body.push(finished_view(summary, notes)),
    };
    if let Some(problem) = &form.problem {
        body = body.push(
            text(problem)
                .size(NOTE_SIZE)
                .wrapping(text::Wrapping::WordOrGlyph)
                .style(problem_text),
        );
    }
    if let Some(busy) = form.busy {
        body = body.push(faded(busy));
    }
    body = body.push(buttons(form));
    let body = scrollable(container(body).padding(24).width(Fill)).height(Shrink);
    frame("修復連結", body, DialogSize::Medium)
}

fn buttons(form: &RepairForm) -> Element<'_, Message> {
    let idle = form.busy.is_none();
    let button = |label: String, kind, message| {
        theme::button(label, Shape::Medium, kind)
            .on_press_maybe(idle.then_some(message).flatten().map(repairing))
    };
    let back = || {
        button(
            "返回".to_owned(),
            Kind::Secondary,
            Some(RepairMessage::Back),
        )
    };
    let cancel = theme::button("取消", Shape::Medium, Kind::Secondary)
        .on_press(repairing(RepairMessage::Leave));
    let actions = match &form.stage {
        Stage::Choosing => row![cancel],
        Stage::Confirming(review) => {
            let (_, links, _) = review.totals();
            let run = (links > 0).then_some(RepairMessage::Run);
            row![
                button(format!("修復 {links} 個連結"), Kind::Primary, run),
                back(),
                cancel
            ]
        }
        Stage::Creating => row![
            button(
                "建立並開啟".to_owned(),
                Kind::Primary,
                Some(RepairMessage::Create)
            ),
            back(),
            cancel
        ],
        Stage::Finished { .. } => row![button(
            "完成".to_owned(),
            Kind::Primary,
            Some(RepairMessage::Leave)
        )],
    };
    actions.spacing(8).into()
}

fn choose(options: &RepairOptions, idle: bool) -> Element<'_, Message> {
    let (question, nothing) = match options.candidates {
        Candidates::Documents(_) => ("改連到哪一份文件？", NO_DOCUMENTS),
        Candidates::Headings(_) => ("改連到哪一個標題？", NO_HEADINGS),
    };
    let intro = column![
        label(lost_target(Some(&options.library), &options.target)),
        faded(format!(
            "書庫裡有 {} 個連結連到這裡，會一起修復。寫入前會先列出來讓你確認。",
            options.links
        )),
    ]
    .spacing(4);
    let mut content = column![intro].spacing(12);
    if options.candidates.is_empty() {
        content = content.push(faded(nothing));
    } else {
        content = content
            .push(label(question))
            .push(listed(candidate_rows(options, idle)));
    }
    if options.omitted > 0 {
        content = content.push(faded(format!(
            "另外還有 {} 個比較不像的沒有列出。",
            options.omitted
        )));
    }
    if let Some(creation) = &options.creation {
        let ask = repairing(RepairMessage::AskCreate);
        let create = theme::button("建立缺少的文件…", Shape::Small, Kind::Secondary)
            .on_press_maybe((idle && creation.is_ok()).then_some(ask));
        let note = match creation {
            Ok(_) => "在連結指向的位置建立空白文件，連結不用改。".to_owned(),
            Err(reason) => format!("不能建立：{reason}"),
        };
        content = content.push(rule::horizontal(1)).push(
            row![create, container(faded(note)).width(Fill)]
                .spacing(12)
                .align_y(Center),
        );
    }
    content.into()
}

fn candidate_rows(options: &RepairOptions, idle: bool) -> Vec<Element<'_, Message>> {
    let details: Vec<(String, String)> = match &options.candidates {
        Candidates::Documents(found) => found.iter().map(document_label).collect(),
        Candidates::Headings(found) => found
            .iter()
            .map(|heading| {
                let place = format!("H{}　#{}", heading.level, heading.anchor);
                (heading.text.clone(), place)
            })
            .collect(),
    };
    let rows = details.into_iter().enumerate();
    rows.map(|(index, (title, place))| {
        let label = column![
            text(title).size(TEXT_SIZE),
            text(place)
                .size(12)
                .wrapping(text::Wrapping::WordOrGlyph)
                .style(faded_text),
        ]
        .spacing(2);
        theme::shaped(label, Shape::Menu, Kind::Text)
            .on_press_maybe(idle.then(|| repairing(RepairMessage::Pick(index))))
            .width(Fill)
            .into()
    })
    .collect()
}

fn document_label(found: &DocumentCandidate) -> (String, String) {
    let mut place = found.document.relative.clone();
    if found.same_name {
        place.push_str("　檔名相同");
    }
    if found.document.archived {
        place.push_str("　已歸檔");
    }
    (found.document.display_title(), place)
}

pub(super) fn listed(rows: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let list = container(Column::with_children(rows).spacing(2)).width(Fill);
    container(container(scrollable(list).height(Shrink)).max_height(LIST_HEIGHT))
        .padding(4)
        .width(Fill)
        .style(theme::style::card)
        .into()
}

pub(super) fn lost_target(library: Option<&LibraryEntry>, target: &BrokenTarget) -> String {
    let name = library
        .and_then(|library| library.relative(&target.path))
        .unwrap_or_else(|| target.path.display().to_string());
    match &target.heading {
        None => format!("找不到檔案「{name}」"),
        Some(heading) => format!("在「{name}」裡找不到標題「{heading}」"),
    }
}

pub(super) fn label<'a>(line: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(line)
        .size(TEXT_SIZE)
        .wrapping(text::Wrapping::WordOrGlyph)
        .into()
}

pub(super) fn faded<'a>(line: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(line)
        .size(NOTE_SIZE)
        .wrapping(text::Wrapping::WordOrGlyph)
        .style(faded_text)
        .into()
}
