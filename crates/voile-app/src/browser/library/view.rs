use iced::widget::{Column, column, container, row, scrollable, text, text_input, tooltip};
use iced::{Center, Element, Fill, Shrink};
use voile_core::library::LibraryEntry;

use super::access::ACCESS_NOTE;
use super::{LibraryMessage, Status, beside};
use crate::browser::search::SearchMessage;
use crate::browser::view::{faded_text, hint};
use crate::browser::{Browser, Message};
use crate::theme::{self, Kind, Shape};

const INTRO: &str = "新增書庫後，會掃描資料夾中所有的 Markdown 文件（.md、.markdown）並建立索引，\
                     供搜尋、標籤等功能使用。不會搬動或改寫原檔；資料夾內的變動會自動反映。";
const RULES: &str = "以「.」開頭的檔案與資料夾、node_modules 不收錄；不跟進捷徑（符號連結）。\
                     彼此包含的資料夾不能同時新增為書庫。";
const EMPTY: &str = "還沒有書庫。按「新增書庫…」選一個資料夾。";
const RESCAN_HINT: &str = "清空這個書庫的索引後重新讀取所有文件（索引有問題時也用這個修復）";
const REMOVE_HINT: &str = "從書庫清單移除並刪除索引；資料夾內的檔案不受影響";

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

impl Browser {
    pub(in crate::browser) fn library_page(&self) -> Element<'_, Message> {
        let libraries = &self.libraries;
        let mut body = column![text(INTRO).size(14).style(faded_text)]
            .spacing(16)
            .max_width(760);
        if let Some(problem) = libraries.problem() {
            body = body.push(text(problem).size(14).style(text::danger));
        }
        let entries = libraries.entries();
        if entries.is_empty() {
            body = body.push(text(EMPTY).size(15));
        } else {
            body = body.push(self.library_search_box());
            if let Some(tags) = self.tag_cloud() {
                body = body.push(tags);
            }
            let rows = entries.iter().map(|entry| self.library_row(entry));
            body = body
                .push(Column::with_children(rows).spacing(10))
                .push(text(ACCESS_NOTE).size(13).style(faded_text));
        }
        let add = theme::button("新增書庫…", Shape::Medium, Kind::Primary)
            .on_press_maybe(libraries.can_add().then_some(library(LibraryMessage::Add)));
        body = body.push(add).push(text(RULES).size(12).style(faded_text));
        scrollable(container(body).padding(24).center_x(Fill))
            .height(Shrink)
            .into()
    }

    fn library_search_box(&self) -> Element<'_, Message> {
        let input = text_input("搜尋書庫…", self.searches.library_input())
            .on_input(|text| Message::Search(SearchMessage::LibraryInput(text)))
            .on_submit(Message::Search(SearchMessage::LibrarySubmit))
            .padding(6)
            .style(theme::style::input);
        let go = theme::button("搜尋", Shape::Medium, Kind::Primary)
            .on_press(Message::Search(SearchMessage::LibrarySubmit));
        row![theme::focus_ring(input), go]
            .spacing(8)
            .align_y(Center)
            .into()
    }

    fn library_row<'a>(&'a self, entry: &'a LibraryEntry) -> Element<'a, Message> {
        let id = entry.id();
        let status = self.libraries.status(id);
        let state = text(describe(status)).size(13);
        let state = if is_problem(status) {
            state.style(text::danger)
        } else {
            state
        };
        let name = text(entry.name()).size(18);
        let name: Element<'_, Message> = match self.access_mark(entry) {
            Some(mark) => beside(name, mark).into(),
            None => name.into(),
        };
        let details = column![
            name,
            text(entry.root().display().to_string())
                .size(13)
                .style(faded_text),
            row![text(self.count_label(entry)).size(13), state].spacing(16),
            self.access_switch(entry),
        ]
        .spacing(4)
        .width(Fill);
        let rescan = theme::button("重新掃描", Shape::Small, Kind::Secondary)
            .on_press(library(LibraryMessage::Rescan(id.clone())));
        let remove = theme::button("移除", Shape::Small, Kind::Secondary)
            .on_press(library(LibraryMessage::Remove(id.clone())));
        let actions = row![
            self.broken_button(entry),
            tooltip(rescan, hint(RESCAN_HINT), tooltip::Position::Bottom),
            tooltip(remove, hint(REMOVE_HINT), tooltip::Position::Bottom),
        ]
        .spacing(8);
        let mut card = column![row![details, actions].spacing(12).align_y(Center)].spacing(10);
        if let Some(broken) = self.broken_section(entry) {
            card = card.push(broken);
        }
        container(card)
            .padding([12, 16])
            .width(Fill)
            .style(theme::style::card)
            .into()
    }

    pub(in crate::browser) fn library_summary(&self) -> Element<'_, Message> {
        let entries = self.libraries.entries();
        let mut body = column![text("書庫").size(18)].spacing(8).max_width(640);
        if entries.is_empty() {
            body = body.push(
                text("還沒有書庫。新增書庫後，其中的文件會建立索引。")
                    .size(13)
                    .style(faded_text),
            );
        }
        for entry in entries {
            let status = self.libraries.status(entry.id());
            body = body.push(
                row![
                    text(entry.name()).size(15),
                    text(format!("{}　{}", self.count_label(entry), brief(status)))
                        .size(13)
                        .style(faded_text),
                ]
                .spacing(12)
                .align_y(Center),
            );
        }
        let manage = theme::button("管理書庫…", Shape::Medium, Kind::Secondary)
            .on_press(library(LibraryMessage::Open));
        body.push(manage).into()
    }

    fn count_label(&self, entry: &LibraryEntry) -> String {
        let archived = self.libraries.archived(entry.id());
        match self.libraries.count(entry.id()) {
            Some(count) if archived > 0 => format!("文件 {count} 份（已歸檔 {archived} 份）"),
            Some(count) => format!("文件 {count} 份"),
            None => "文件數尚未得知".to_owned(),
        }
    }
}

fn describe(status: &Status) -> String {
    match status {
        Status::Opening => "準備中…".to_owned(),
        Status::Scanning { done, total } => format!("掃描中 {done}／{total}"),
        Status::Ready { .. } => "已就緒".to_owned(),
        Status::Unavailable { reason, .. } => format!("無法存取（保留上次的索引）：{reason}"),
        Status::Failed(reason) => format!("無法建立索引：{reason}"),
    }
}

fn brief(status: &Status) -> String {
    match status {
        Status::Unavailable { .. } => "無法存取".to_owned(),
        Status::Failed(_) => "無法建立索引".to_owned(),
        _ => describe(status),
    }
}

fn is_problem(status: &Status) -> bool {
    matches!(status, Status::Unavailable { .. } | Status::Failed(_))
}
