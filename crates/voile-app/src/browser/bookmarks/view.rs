use std::path::Path;

use iced::widget::{
    Column, column, container, mouse_area, row, scrollable, text, text_input, tooltip,
};
use iced::{Center, Element, Fill, mouse};
use voile_core::bookmarks::{Bookmark, Visit, now};

use super::{BookmarkMessage, Pane, bookmark};
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::theme::{self, Icon, IconShape, Kind, Shape};

const NO_BOOKMARKS: &str = "還沒有書籤。在文件頁面按工具列的書籤圖示（Ctrl+D）加入；\
                            加入時會記下畫面頂端所在的章節，開啟時跳到那裡。";
const NO_VISITS: &str = "還沒有閱讀紀錄。開啟的文件會依時間記在這裡（每份文件一筆，最多 500 份）。";
const MISSING: &str = "失效：找不到檔案（可能已被刪除，或在書庫外、用其他程式移動）";

impl Browser {
    pub(in crate::browser) fn bookmark_button(&self) -> Element<'_, Message> {
        let marked = self.active_tab().and_then(|tab| self.is_bookmarked(tab));
        let (icon, kind, tip) = if marked == Some(true) {
            (
                Icon::BookmarkFilled,
                Kind::Selected,
                "移除這份文件的書籤（Ctrl+D）",
            )
        } else {
            (
                Icon::Bookmark,
                Kind::Icon,
                "把這份文件加入書籤，記下目前的章節（Ctrl+D）",
            )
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
        let filter = text_input("篩選：名稱、章節或路徑…", &self.bookmarks.filter)
            .on_input(|text| bookmark(BookmarkMessage::Filter(text)))
            .padding(6)
            .style(theme::style::input);
        let mut body = column![switch, theme::focus_ring(filter),]
            .spacing(14)
            .max_width(860);
        if let Some(problem) = self.bookmarks.problem() {
            body = body.push(text(problem).size(13).style(text::danger));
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
            return text(NO_BOOKMARKS).size(15).into();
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
                details.push(format!("{}加入", ago(bookmark.added, now)));
            }
            entry(
                Pane::Bookmarks,
                &bookmark.path,
                bookmark.display_title(),
                details.join("　"),
                missing,
            )
        });
        let missing = state
            .list
            .entries()
            .iter()
            .filter(|bookmark| state.missing.contains(&bookmark.path))
            .count();
        let mut list = column![self.count_line(shown.len(), state.list.len(), "個書籤")]
            .push(Column::with_children(rows).spacing(8))
            .spacing(10);
        if missing > 0 {
            list = list.push(
                theme::button(
                    format!("移除失效的書籤（{missing} 個）"),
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
            return text(NO_VISITS).size(15).into();
        }
        let shown: Vec<&Visit> = state
            .visits
            .entries()
            .iter()
            .filter(|visit| visit.matches(&state.filter))
            .collect();
        let now = now();
        let rows = shown.iter().map(|visit| {
            let details = format!("{}　{}", ago(visit.at, now), visit.path.display());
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
                text("確定要清除全部的閱讀紀錄嗎？").size(13),
                theme::button("清除", Shape::Small, Kind::Danger)
                    .on_press(bookmark(BookmarkMessage::ConfirmClear(true))),
                theme::button("取消", Shape::Small, Kind::Secondary)
                    .on_press(bookmark(BookmarkMessage::ConfirmClear(false))),
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        } else {
            theme::button("清除閱讀紀錄…", Shape::Small, Kind::Secondary)
                .on_press(bookmark(BookmarkMessage::Clear))
                .into()
        };
        column![
            self.count_line(shown.len(), state.visits.len(), "份文件"),
            Column::with_children(rows).spacing(8),
            clear,
        ]
        .spacing(10)
        .into()
    }

    fn count_line(&self, shown: usize, total: usize, unit: &str) -> Element<'_, Message> {
        let line = if self.bookmarks.filter.trim().is_empty() {
            format!("共 {total} {unit}")
        } else if shown == 0 {
            format!(
                "沒有符合「{}」的項目（共 {total} {unit}）",
                self.bookmarks.filter.trim()
            )
        } else {
            format!("符合 {shown} {unit}（共 {total} {unit}）")
        };
        text(line).size(13).style(faded_text).into()
    }
}

fn pane_button<'a>(pane: Pane, current: Pane) -> Element<'a, Message> {
    theme::button(pane.title(), Shape::Small, Kind::chosen(pane == current))
        .on_press(bookmark(BookmarkMessage::Show(pane)))
        .into()
}

fn remove_hint(pane: Pane) -> &'static str {
    match pane {
        Pane::Bookmarks => "移除這個書籤",
        Pane::Visits => "刪除這筆紀錄",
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
        text(title).size(16),
        text(details).size(12).style(faded_text)
    ]
    .spacing(4);
    if missing {
        card = card.push(text(MISSING).size(12).style(text::danger));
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

pub(in crate::browser) fn ago(at: u64, now: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let elapsed = now.saturating_sub(at);
    match elapsed {
        0..MINUTE => "剛剛".to_owned(),
        MINUTE..HOUR => format!("{} 分鐘前", elapsed / MINUTE),
        HOUR..DAY => format!("{} 小時前", elapsed / HOUR),
        _ if elapsed < 30 * DAY => format!("{} 天前", elapsed / DAY),
        _ if elapsed < 365 * DAY => format!("{} 個月前", elapsed / (30 * DAY)),
        _ => format!("{} 年前", elapsed / (365 * DAY)),
    }
}
