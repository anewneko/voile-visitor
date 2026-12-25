use std::path::Path;

use iced::widget::{
    Column, column, container, mouse_area, row, scrollable, text, text_input, tooltip,
};
use iced::{Center, Element, Fill, mouse};
use voile_core::bookmarks::{Bookmark, Visit, now};

use super::{BookmarkMessage, Pane, bookmark};
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::i18n::common::Common;
use crate::i18n::{Details, bookmarks as words};
use crate::theme::{self, Icon, IconShape, Kind, Shape};

impl Browser {
    pub(in crate::browser) fn bookmark_button(&self) -> Element<'_, Message> {
        let marked = self.active_tab().and_then(|tab| self.is_bookmarked(tab));
        let (icon, kind, tip) = if marked == Some(true) {
            (
                Icon::BookmarkFilled,
                Kind::Selected,
                words::Button::RemoveTip,
            )
        } else {
            (Icon::Bookmark, Kind::Icon, words::Button::AddTip)
        };
        let toggle = theme::icon_button(icon, IconShape::Medium, kind)
            .on_press_maybe(marked.map(|_| bookmark(BookmarkMessage::Toggle)));
        tooltip(toggle, hint(tip), tooltip::Position::Bottom).into()
    }

    pub(in crate::browser) fn bookmark_page(&self) -> Element<'_, Message> {
        let pane = self.bookmarks.pane;
        let switch = row![
            pane_button(Pane::Bookmarks, pane),
            pane_button(Pane::Visits, pane)
        ]
        .spacing(6);
        let filter = text_input(&words::Page::Filter.to_string(), &self.bookmarks.filter)
            .on_input(|text| bookmark(BookmarkMessage::Filter(text)))
            .padding(6)
            .style(theme::style::input);
        let mut body = column![switch, theme::focus_ring(filter),]
            .spacing(14)
            .max_width(860);
        if let Some(problem) = self.bookmarks.problem() {
            body = body.push(theme::user_text(problem).size(13).style(text::danger));
        }
        body = body.push(match pane {
            Pane::Bookmarks => self.bookmark_list(),
            Pane::Visits => self.visit_list(),
        });
        scrollable(container(body).padding(24).center_x(Fill))
            .height(Fill)
            .into()
    }

    fn bookmark_list(&self) -> Element<'_, Message> {
        let state = &self.bookmarks;
        if state.list.is_empty() {
            return text(words::Page::NoBookmarks).size(15).into();
        }
        let shown: Vec<&Bookmark> = state
            .list
            .entries()
            .iter()
            .filter(|bookmark| bookmark.matches(&state.filter))
            .collect();
        let now = now();
        let rows = shown.iter().map(|bookmark| {
            let missing = state.missing.contains(&bookmark.path);
            let mut details = Vec::new();
            if let Some(section) = &bookmark.section {
                details.push(format!("› {section}"));
            }
            details.push(bookmark.path.display().to_string());
            if bookmark.added > 0 {
                details.push(added(bookmark.added, now).to_string());
            }
            entry(
                Pane::Bookmarks,
                &bookmark.path,
                bookmark.display_title(),
                Details(details).to_string(),
                missing,
            )
        });
        let missing = state
            .list
            .entries()
            .iter()
            .filter(|bookmark| state.missing.contains(&bookmark.path))
            .count();
        let mut list = column![self.count_line(Pane::Bookmarks, shown.len(), state.list.len())]
            .push(Column::with_children(rows).spacing(8))
            .spacing(10);
        if missing > 0 {
            list = list.push(
                theme::button(
                    words::Page::RemoveMissing { count: missing },
                    Shape::Small,
                    Kind::Secondary,
                )
                .on_press(bookmark(BookmarkMessage::RemoveMissing(Pane::Bookmarks))),
            );
        }
        list.into()
    }

    fn visit_list(&self) -> Element<'_, Message> {
        let state = &self.bookmarks;
        if state.visits.is_empty() {
            return text(words::Page::NoVisits).size(15).into();
        }
        let shown: Vec<&Visit> = state
            .visits
            .entries()
            .iter()
            .filter(|visit| visit.matches(&state.filter))
            .collect();
        let now = now();
        let rows = shown.iter().map(|visit| {
            let when = ago(visit.at, now).to_string();
            let details = Details(vec![when, visit.path.display().to_string()]).to_string();
            entry(
                Pane::Visits,
                &visit.path,
                visit.display_title(),
                details,
                state.missing.contains(&visit.path),
            )
        });
        let clear: Element<'_, Message> = if state.confirm_clear {
            row![
                text(words::Page::ClearQuestion).size(13),
                theme::button(words::Page::Clear, Shape::Small, Kind::Danger)
                    .on_press(bookmark(BookmarkMessage::ConfirmClear(true))),
                theme::button(Common::Cancel, Shape::Small, Kind::Secondary)
                    .on_press(bookmark(BookmarkMessage::ConfirmClear(false))),
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        } else {
            theme::button(words::Page::ClearVisits, Shape::Small, Kind::Secondary)
                .on_press(bookmark(BookmarkMessage::Clear))
                .into()
        };
        column![
            self.count_line(Pane::Visits, shown.len(), state.visits.len()),
            Column::with_children(rows).spacing(8),
            clear,
        ]
        .spacing(10)
        .into()
    }

    fn count_line(&self, pane: Pane, shown: usize, total: usize) -> Element<'_, Message> {
        let filter = self.bookmarks.filter.trim();
        let line = match (pane, shown) {
            (Pane::Bookmarks, _) if filter.is_empty() => words::Count::AllBookmarks { total },
            (Pane::Visits, _) if filter.is_empty() => words::Count::AllVisits { total },
            (Pane::Bookmarks, 0) => words::Count::NoBookmarkFound {
                filter: filter.to_owned(),
                total,
            },
            (Pane::Visits, 0) => words::Count::NoVisitFound {
                filter: filter.to_owned(),
                total,
            },
            (Pane::Bookmarks, shown) => words::Count::BookmarksFound { shown, total },
            (Pane::Visits, shown) => words::Count::VisitsFound { shown, total },
        };
        text(line).size(13).style(faded_text).into()
    }
}

fn pane_button<'a>(pane: Pane, current: Pane) -> Element<'a, Message> {
    theme::button(pane.title(), Shape::Small, Kind::chosen(pane == current))
        .on_press(bookmark(BookmarkMessage::Show(pane)))
        .into()
}

fn remove_hint(pane: Pane) -> words::Page {
    match pane {
        Pane::Bookmarks => words::Page::RemoveBookmarkTip,
        Pane::Visits => words::Page::RemoveVisitTip,
    }
}

fn entry<'a>(
    pane: Pane,
    path: &Path,
    title: String,
    details: String,
    missing: bool,
) -> Element<'a, Message> {
    let mut card = column![
        theme::user_text(title).size(16),
        theme::user_text(details).size(12).style(faded_text)
    ]
    .spacing(4);
    if missing {
        card = card.push(text(words::Page::Missing).size(12).style(text::danger));
    }
    let card = container(card)
        .padding([8, 12])
        .width(Fill)
        .style(theme::style::card);
    let pick = |background| {
        bookmark(BookmarkMessage::Pick {
            pane,
            path: path.to_path_buf(),
            background,
        })
    };
    let card = mouse_area(card)
        .on_press(pick(false))
        .on_middle_press(pick(true))
        .interaction(mouse::Interaction::Pointer);
    let remove = theme::icon_button(Icon::Close, IconShape::Small, Kind::Icon).on_press(bookmark(
        BookmarkMessage::Remove {
            pane,
            path: path.to_path_buf(),
        },
    ));
    let remove = tooltip(remove, hint(remove_hint(pane)), tooltip::Position::Left);
    row![card, remove].spacing(4).align_y(Center).into()
}

pub(in crate::browser) fn ago(at: u64, now: u64) -> words::Ago {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let elapsed = now.saturating_sub(at);
    match elapsed {
        0..MINUTE => words::Ago::Now,
        MINUTE..HOUR => words::Ago::Minutes {
            count: elapsed / MINUTE,
        },
        HOUR..DAY => words::Ago::Hours {
            count: elapsed / HOUR,
        },
        _ if elapsed < 30 * DAY => words::Ago::Days {
            count: elapsed / DAY,
        },
        _ if elapsed < 365 * DAY => words::Ago::Months {
            count: elapsed / (30 * DAY),
        },
        _ => words::Ago::Years {
            count: elapsed / (365 * DAY),
        },
    }
}

fn added(at: u64, now: u64) -> words::Added {
    match ago(at, now) {
        words::Ago::Now => words::Added::Now,
        words::Ago::Minutes { count } => words::Added::Minutes { count },
        words::Ago::Hours { count } => words::Added::Hours { count },
        words::Ago::Days { count } => words::Added::Days { count },
        words::Ago::Months { count } => words::Added::Months { count },
        words::Ago::Years { count } => words::Added::Years { count },
    }
}
