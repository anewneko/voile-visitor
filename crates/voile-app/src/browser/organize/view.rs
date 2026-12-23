use iced::widget::{
    Column, Space, button, checkbox, column, container, row, scrollable, text, text_input, tooltip,
};
use iced::{Element, Fill};
use voile_core::organize::Insertion;

use super::confirm_view::confirm;
use super::form::{Kind, Listed, MergeForm, MoveForm, Organize, SplitForm, Step, filtered};
use super::{Edit, OrganizeMessage, organizing};
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::theme;

pub(super) const TEXT_SIZE: f32 = 14.0;
const LIST_HEIGHT: f32 = 220.0;

fn edit(edit: Edit) -> Message {
    organizing(OrganizeMessage::Edit(edit))
}

pub(super) fn label<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(content).size(TEXT_SIZE).into()
}

pub(super) fn heading<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(content)
        .size(TEXT_SIZE)
        .font(crate::render::ui_bold_font())
        .into()
}

pub(super) fn action(
    content: &str,
    message: Option<Message>,
    primary: bool,
) -> Element<'_, Message> {
    button(text(content).size(TEXT_SIZE))
        .on_press_maybe(message)
        .padding([6, 16])
        .style(if primary {
            theme::style::primary_button
        } else {
            theme::style::secondary_button
        })
        .into()
}

fn choice<'a>(content: String, chosen: bool, message: Message) -> Element<'a, Message> {
    button(text(content).size(TEXT_SIZE))
        .on_press(message)
        .width(Fill)
        .padding([4, 10])
        .style(if chosen {
            theme::style::selected_row
        } else {
            theme::style::text_button
        })
        .into()
}

fn listed_row<'a>(listed: &Listed, chosen: bool, message: Message) -> Element<'a, Message> {
    choice(
        format!("{}　{}", listed.title, listed.relative),
        chosen,
        message,
    )
}

fn list<'a>(rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let empty = rows.is_empty();
    let content: Element<'a, Message> = if empty {
        text("沒有符合的文件")
            .size(TEXT_SIZE)
            .style(faded_text)
            .into()
    } else {
        Column::with_children(rows).spacing(1).into()
    };
    container(scrollable(content).height(LIST_HEIGHT))
        .padding(4)
        .style(theme::style::card)
        .into()
}

fn input<'a>(
    placeholder: &str,
    value: &str,
    change: impl Fn(String) -> Edit + 'a,
) -> Element<'a, Message> {
    let input = text_input(placeholder, value)
        .on_input(move |value| edit(change(value)))
        .size(TEXT_SIZE)
        .padding([5, 8])
        .style(theme::style::input);
    theme::focus_ring(input).into()
}

fn filter_input(filter: &str) -> Element<'_, Message> {
    input("篩選：標題或路徑…", filter, Edit::Filter)
}

fn symbol<'a>(label: &'a str, tip: &'a str, change: Option<Edit>) -> Element<'a, Message> {
    let button = action(label, change.map(edit), false);
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

impl Browser {
    pub(in crate::browser) fn organize_view<'a>(organize: &'a Organize) -> Element<'a, Message> {
        let title = match organize.kind {
            Kind::Move(_) => "搬移段落",
            Kind::Split(_) => "拆分文件",
            Kind::Merge(_) => "合併文件",
        };
        let body: Element<'a, Message> = match &organize.step {
            Step::Choose => match &organize.kind {
                Kind::Move(form) => move_view(form, &organize.source),
                Kind::Split(form) => split_view(form),
                Kind::Merge(form) => merge_view(form),
            },
            Step::Planning => label("正在計算會改動的檔案與連結…"),
            Step::Running => label("正在寫入…"),
            Step::Confirm(plan) => confirm(organize, plan),
            Step::Finished(lines) => column![
                heading("已完成，但有些文件沒有更新："),
                Column::with_children(lines.iter().map(|line| label(line.as_str()))).spacing(4),
                action("關閉", Some(Message::CloseDialog), true),
            ]
            .spacing(12)
            .into(),
            Step::Failed(reason) => column![
                heading("無法進行"),
                label(reason.as_str()),
                row![
                    action("返回", Some(organizing(OrganizeMessage::Back)), true),
                    action("取消", Some(Message::CloseDialog), false),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .into(),
        };
        let body = scrollable(container(body).padding([20, 28]).width(Fill)).height(Fill);
        frame(title, body, DialogSize::Large)
    }
}

fn buttons<'a>(ready: bool) -> Element<'a, Message> {
    row![
        action(
            "下一步",
            ready.then(|| organizing(OrganizeMessage::Plan)),
            true
        ),
        action("取消", Some(Message::CloseDialog), false),
    ]
    .spacing(8)
    .into()
}

fn move_view<'a>(form: &'a MoveForm, source: &'a std::path::Path) -> Element<'a, Message> {
    let mut scope = column![heading("要搬的範圍")].spacing(4);
    scope = scope.push(choice(
        format!("選取的 {} 個區塊", form.selected.len()),
        !form.whole_section,
        edit(Edit::WholeSection(false)),
    ));
    if let Some((range, title)) = &form.section {
        scope = scope.push(choice(
            format!("整節「{title}」（{} 個區塊）", range.len()),
            form.whole_section,
            edit(Edit::WholeSection(true)),
        ));
    }
    let mut target = column![
        heading("搬到哪裡"),
        row![
            choice(
                "書庫內的文件".to_owned(),
                !form.new_file,
                edit(Edit::NewFile(false))
            ),
            choice(
                "新文件…".to_owned(),
                form.new_file,
                edit(Edit::NewFile(true))
            ),
        ]
        .spacing(8),
    ]
    .spacing(6);
    if form.new_file {
        target = target.push(label("新文件的路徑（相對於書庫根目錄）"));
        target = target.push(input("資料夾/檔名.md", &form.new_path, Edit::NewPath));
    } else {
        let source_skip = |path: &std::path::Path| path == source;
        let rows = filtered(&form.documents, &form.filter, source_skip)
            .into_iter()
            .map(|listed| {
                let chosen = form.target.as_ref() == Some(&listed.path);
                listed_row(listed, chosen, edit(Edit::Target(listed.path.clone())))
            })
            .collect();
        target = target.push(filter_input(&form.filter)).push(list(rows));
        if form.target.is_some() {
            target = target.push(heading("位置")).push(places(form));
        }
    }
    column![scope, target, buttons(form.ready())]
        .spacing(18)
        .into()
}

fn places(form: &MoveForm) -> Element<'_, Message> {
    let mut rows = vec![
        choice(
            "文件開頭".to_owned(),
            form.at == Insertion::Start,
            edit(Edit::Insert(Insertion::Start)),
        ),
        choice(
            "文件結尾".to_owned(),
            form.at == Insertion::End,
            edit(Edit::Insert(Insertion::End)),
        ),
    ];
    for (nth, (level, title)) in form.headings.iter().enumerate() {
        let indent = "　".repeat(usize::from(level.saturating_sub(1)));
        let after = Insertion::AfterHeading(nth);
        let end = Insertion::SectionEnd(nth);
        rows.push(choice(
            format!("{indent}「{title}」之後"),
            form.at == after,
            edit(Edit::Insert(after)),
        ));
        rows.push(choice(
            format!("{indent}「{title}」這一節的最後"),
            form.at == end,
            edit(Edit::Insert(end)),
        ));
    }
    container(scrollable(Column::with_children(rows).spacing(1)).height(LIST_HEIGHT))
        .padding(4)
        .style(theme::style::card)
        .into()
}

fn split_view(form: &SplitForm) -> Element<'_, Message> {
    let levels = row(form.levels.iter().map(|(level, count)| {
        choice(
            format!("依 {level} 級標題（{count} 節）"),
            form.level == *level,
            edit(Edit::Level(*level)),
        )
    }))
    .spacing(6);
    let names = Column::with_children(form.titles.iter().zip(&form.names).enumerate().map(
        |(index, (title, name))| {
            row![
                container(label(title.as_str())).width(220),
                input("檔名", name, move |value| Edit::Name(index, value)),
                label(".md"),
            ]
            .spacing(8)
            .into()
        },
    ))
    .spacing(6);
    column![
        heading("依哪一層標題拆分"),
        levels,
        heading("新文件"),
        text(format!("放在 {}", form.folder.display()))
            .size(TEXT_SIZE)
            .style(faded_text),
        names,
        label("原檔保留前言，被拆走的各節換成連到新文件的清單。"),
        buttons(!form.titles.is_empty()),
    ]
    .spacing(12)
    .into()
}

fn merge_view(form: &MergeForm) -> Element<'_, Message> {
    let order = Column::with_children(form.order.iter().enumerate().map(|(index, listed)| {
        let first = if index == 0 {
            "（合併到這份）"
        } else {
            ""
        };
        row![
            container(label(format!(
                "{}. {}　{}{first}",
                index + 1,
                listed.title,
                listed.relative
            )))
            .width(Fill),
            symbol(
                "↑",
                "往上移",
                (index > 0).then_some(Edit::Shift(index, true))
            ),
            symbol(
                "↓",
                "往下移",
                (index + 1 < form.order.len()).then_some(Edit::Shift(index, false))
            ),
            symbol(
                "×",
                "不合併這份文件",
                (form.order.len() > 1).then_some(Edit::Remove(index))
            ),
        ]
        .spacing(4)
        .into()
    }))
    .spacing(4);
    let in_order = |path: &std::path::Path| form.order.iter().any(|known| known.path == path);
    let rows = filtered(&form.documents, &form.filter, in_order)
        .into_iter()
        .map(|listed| listed_row(listed, false, edit(Edit::Add(listed.path.clone()))))
        .collect();
    column![
        heading("合併的順序"),
        order,
        heading("加入其他文件（點一下加到最後）"),
        filter_input(&form.filter),
        list(rows),
        checkbox(form.demote)
            .label("被併入文件的標題層級各下移一層")
            .on_toggle(|value| edit(Edit::Demote(value)))
            .text_size(TEXT_SIZE),
        checkbox(form.redirect)
            .label("保留被併入的原檔，內容換成一行連到新位置的轉址（不勾則刪除原檔）")
            .on_toggle(|value| edit(Edit::Redirect(value)))
            .text_size(TEXT_SIZE),
        Space::new().height(4),
        buttons(form.order.len() >= 2),
    ]
    .spacing(10)
    .into()
}
