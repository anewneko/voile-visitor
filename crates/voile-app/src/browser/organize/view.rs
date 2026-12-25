use iced::widget::{
    Column, Space, checkbox, column, container, row, scrollable, text, text_input, tooltip,
};
use iced::{Center, Element, Fill};
use voile_core::organize::Insertion;

use super::confirm_view::confirm;
use super::form::{Kind, Listed, MergeForm, MoveForm, Organize, SplitForm, Step, filtered};
use super::{Edit, OrganizeMessage, organizing};
use crate::browser::dialog::{DialogSize, frame};
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::i18n::Details;
use crate::i18n::common::Common;
use crate::i18n::organize as words;
use crate::theme::{self, Icon, IconShape, Shape};

pub(super) const TEXT_SIZE: f32 = 14.0;
const LIST_HEIGHT: f32 = 220.0;

fn edit(edit: Edit) -> Message {
    organizing(OrganizeMessage::Edit(edit))
}

pub(super) fn label<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    theme::user_text(content).size(TEXT_SIZE).into()
}

pub(super) fn heading<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    theme::user_text(content)
        .size(TEXT_SIZE)
        .font(crate::render::ui_bold_font())
        .into()
}

pub(super) fn action<'a>(
    content: impl text::IntoFragment<'a>,
    message: Option<Message>,
    primary: bool,
) -> Element<'a, Message> {
    let kind = if primary {
        theme::Kind::Primary
    } else {
        theme::Kind::Secondary
    };
    theme::button(content, Shape::Medium, kind)
        .on_press_maybe(message)
        .into()
}

fn choice<'a>(
    content: impl text::IntoFragment<'a>,
    chosen: bool,
    message: Message,
) -> Element<'a, Message> {
    theme::button(content, Shape::Menu, theme::Kind::row(chosen))
        .on_press(message)
        .width(Fill)
        .into()
}

fn listed_row<'a>(listed: &Listed, chosen: bool, message: Message) -> Element<'a, Message> {
    let details = Details(vec![listed.title.clone(), listed.relative.clone()]);
    choice(details.to_string(), chosen, message)
}

fn list<'a>(rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let empty = rows.is_empty();
    let content: Element<'a, Message> = if empty {
        text(words::Organize::NothingFound)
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
    input(&words::Organize::Filter.to_string(), filter, Edit::Filter)
}

fn symbol<'a>(icon: Icon, tip: words::Merge, change: Option<Edit>) -> Element<'a, Message> {
    let button = theme::icon_button(icon, IconShape::Small, theme::Kind::Icon)
        .on_press_maybe(change.map(edit));
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

impl Browser {
    pub(in crate::browser) fn organize_view<'a>(organize: &'a Organize) -> Element<'a, Message> {
        let title = match organize.kind {
            Kind::Move(_) => words::Organize::Moving,
            Kind::Split(_) => words::Organize::Splitting,
            Kind::Merge(_) => words::Organize::Merging,
        };
        let body: Element<'a, Message> = match &organize.step {
            Step::Choose => match &organize.kind {
                Kind::Move(form) => move_view(form, &organize.source),
                Kind::Split(form) => split_view(form),
                Kind::Merge(form) => merge_view(form),
            },
            Step::Planning => label(words::Organize::Planning),
            Step::Running => label(words::Organize::Running),
            Step::Confirm(plan) => confirm(organize, plan),
            Step::Finished(lines) => column![
                heading(words::Organize::Unfinished),
                Column::with_children(lines.iter().map(label)).spacing(4),
                action(words::Organize::Close, Some(Message::CloseDialog), true),
            ]
            .spacing(12)
            .into(),
            Step::Failed(reason) => column![
                heading(words::Organize::Failed),
                label(reason),
                row![
                    action(
                        words::Organize::Back,
                        Some(organizing(OrganizeMessage::Back)),
                        true
                    ),
                    action(Common::Cancel, Some(Message::CloseDialog), false),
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
            words::Organize::Next,
            ready.then(|| organizing(OrganizeMessage::Plan)),
            true
        ),
        action(Common::Cancel, Some(Message::CloseDialog), false),
    ]
    .spacing(8)
    .into()
}

fn move_view<'a>(form: &'a MoveForm, source: &'a std::path::Path) -> Element<'a, Message> {
    let mut scope = column![heading(words::Move::Scope)].spacing(4);
    scope = scope.push(choice(
        words::Move::Selection {
            blocks: form.selected.len(),
        },
        !form.whole_section,
        edit(Edit::WholeSection(false)),
    ));
    if let Some((range, title)) = &form.section {
        scope = scope.push(choice(
            words::Move::Section {
                title: title.clone(),
                blocks: range.len(),
            },
            form.whole_section,
            edit(Edit::WholeSection(true)),
        ));
    }
    let mut target = column![
        heading(words::Move::Target),
        row![
            choice(
                words::Move::ExistingDocument,
                !form.new_file,
                edit(Edit::NewFile(false))
            ),
            choice(
                words::Move::NewDocument,
                form.new_file,
                edit(Edit::NewFile(true))
            ),
        ]
        .spacing(8),
    ]
    .spacing(6);
    if form.new_file {
        target = target.push(label(words::Move::NewPath));
        target = target.push(input(
            &words::Move::NewPathInput.to_string(),
            &form.new_path,
            Edit::NewPath,
        ));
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
            target = target.push(heading(Common::Position)).push(places(form));
        }
    }
    column![scope, target, buttons(form.ready())]
        .spacing(18)
        .into()
}

fn places(form: &MoveForm) -> Element<'_, Message> {
    let mut rows = vec![
        choice(
            words::Move::AtStart,
            form.at == Insertion::Start,
            edit(Edit::Insert(Insertion::Start)),
        ),
        choice(
            words::Move::AtEnd,
            form.at == Insertion::End,
            edit(Edit::Insert(Insertion::End)),
        ),
    ];
    for (nth, (level, title)) in form.headings.iter().enumerate() {
        let indent = "　".repeat(usize::from(level.saturating_sub(1)));
        let after = Insertion::AfterHeading(nth);
        let end = Insertion::SectionEnd(nth);
        rows.push(choice(
            words::Move::AfterHeading {
                indent: indent.clone(),
                title: title.clone(),
            },
            form.at == after,
            edit(Edit::Insert(after)),
        ));
        rows.push(choice(
            words::Move::SectionEnd {
                indent,
                title: title.clone(),
            },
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
            words::Split::ByLevel {
                level: *level,
                sections: *count,
            },
            form.level == *level,
            edit(Edit::Level(*level)),
        )
    }))
    .spacing(6);
    let names = Column::with_children(form.titles.iter().zip(&form.names).enumerate().map(
        |(index, (title, name))| {
            row![
                container(label(title.as_str())).width(220),
                input(&words::Split::Name.to_string(), name, move |value| {
                    Edit::Name(index, value)
                }),
                label(".md"),
            ]
            .spacing(8)
            .into()
        },
    ))
    .spacing(6);
    column![
        heading(words::Split::Level),
        levels,
        heading(words::Split::NewDocuments),
        text(words::Split::Folder {
            path: form.folder.display().to_string(),
        })
        .size(TEXT_SIZE)
        .style(faded_text),
        names,
        label(words::Split::Note),
        buttons(!form.titles.is_empty()),
    ]
    .spacing(12)
    .into()
}

fn merge_view(form: &MergeForm) -> Element<'_, Message> {
    let order = Column::with_children(form.order.iter().enumerate().map(|(index, listed)| {
        let (title, place) = (listed.title.clone(), listed.relative.clone());
        let line = match index + 1 {
            number @ 1 => words::Merge::FirstRow {
                number,
                title,
                place,
            },
            number => words::Merge::Row {
                number,
                title,
                place,
            },
        };
        row![
            container(label(line)).width(Fill),
            symbol(
                Icon::ArrowUp,
                words::Merge::MoveUp,
                (index > 0).then_some(Edit::Shift(index, true))
            ),
            symbol(
                Icon::ArrowDown,
                words::Merge::MoveDown,
                (index + 1 < form.order.len()).then_some(Edit::Shift(index, false))
            ),
            symbol(
                Icon::Close,
                words::Merge::LeaveOut,
                (form.order.len() > 1).then_some(Edit::Remove(index))
            ),
        ]
        .spacing(4)
        .align_y(Center)
        .into()
    }))
    .spacing(4);
    let in_order = |path: &std::path::Path| form.order.iter().any(|known| known.path == path);
    let rows = filtered(&form.documents, &form.filter, in_order)
        .into_iter()
        .map(|listed| listed_row(listed, false, edit(Edit::Add(listed.path.clone()))))
        .collect();
    column![
        heading(words::Merge::Order),
        order,
        heading(words::Merge::Add),
        filter_input(&form.filter),
        list(rows),
        checkbox(form.demote)
            .label(words::Merge::Demote)
            .on_toggle(|value| edit(Edit::Demote(value)))
            .text_size(TEXT_SIZE),
        checkbox(form.redirect)
            .label(words::Merge::Redirect)
            .on_toggle(|value| edit(Edit::Redirect(value)))
            .text_size(TEXT_SIZE),
        Space::new().height(4),
        buttons(form.order.len() >= 2),
    ]
    .spacing(10)
    .into()
}
