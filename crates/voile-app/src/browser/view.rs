use iced::widget::text::Wrapping;
use iced::widget::{
    Column, button, column, container, keyed_column, mouse_area, row, scrollable, stack, text,
    text_input, tooltip,
};
use iced::{Center, Color, Element, Fill, Shrink, Theme, border};
use voile_core::link::History;

use super::bookmarks::{BookmarkMessage, Pane};
use super::find;
use super::library::LibraryMessage;
use super::links::{LinkMessage, RelocateMessage};
use super::middle_click::middle_click;
use super::tab::{Content, Tab};
use super::{APP_NAME, Browser, Message};
use crate::{conflict, editor};

const TAB_WIDTH: f32 = 200.0;
pub(super) const BAR_TEXT_SIZE: f32 = 14.0;

impl Browser {
    pub(crate) fn view(&self) -> Element<'_, Message> {
        let mut layout = column![self.tab_bar(), self.toolbar()];
        if let Some(tags) = self.tag_bar() {
            layout = layout.push(tags);
        }
        layout = layout.push(self.content());
        if let Some(status) = &self.status {
            layout = layout.push(
                container(text(status).size(13))
                    .padding([4, 10])
                    .width(Fill)
                    .style(bar_style),
            );
        }
        layout.width(Fill).height(Fill).into()
    }

    fn tab_bar(&self) -> Element<'_, Message> {
        let tabs = self.tabs.iter().map(|tab| self.tab_view(tab));
        let add = button(text("+").size(16))
            .on_press(Message::NewTab)
            .padding([2, 10])
            .style(button::text);
        let tabs = scrollable(row(tabs).spacing(2))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(3).scroller_width(3),
            ))
            .width(Shrink);
        let bar = row![
            tabs,
            tooltip(add, hint("新分頁（Ctrl+T）"), tooltip::Position::Bottom),
        ]
        .spacing(2)
        .align_y(Center);
        container(bar)
            .padding([4, 6])
            .width(Fill)
            .style(bar_style)
            .into()
    }

    fn tab_view<'a>(&self, tab: &'a Tab) -> Element<'a, Message> {
        let active = self.active == Some(tab.id);
        let label = text(self.marked_label(tab))
            .size(13)
            .wrapping(Wrapping::None);
        let close = button(text("×").size(14))
            .on_press(Message::CloseTab(tab.id))
            .padding([0, 4])
            .style(button::text);
        let body = row![container(label).width(Fill).clip(true), close]
            .spacing(4)
            .align_y(Center);
        let styled = container(body)
            .padding([4, 8])
            .width(TAB_WIDTH)
            .style(move |theme| tab_style(theme, active));
        let area = mouse_area(styled)
            .on_press(Message::TabPressed(tab.id))
            .on_middle_press(Message::CloseTab(tab.id))
            .on_enter(Message::TabHovered(tab.id));
        tooltip(area, hint(tab.location()), tooltip::Position::Bottom).into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let history = self.active_tab().map(|tab| &tab.history);
        let can_back = history.is_some_and(History::can_go_back);
        let can_forward = history.is_some_and(History::can_go_forward);
        let can_save = self
            .active_tab()
            .and_then(|tab| tab.content.loaded())
            .is_some_and(|loaded| loaded.editor.is_modified() && loaded.prompt.is_none());
        let address = text_input("輸入檔案路徑或搜尋書庫，按 Enter", &self.address)
            .id(Self::address_id())
            .on_input(Message::AddressChanged)
            .on_submit(Message::AddressSubmitted)
            .size(BAR_TEXT_SIZE)
            .padding(6);
        let bar = row![
            nav_button("←", "上一頁（Alt+←）", can_back.then_some(Message::Back)),
            nav_button(
                "→",
                "下一頁（Alt+→）",
                can_forward.then_some(Message::Forward)
            ),
            nav_button(
                "重新載入",
                "重新載入（F5）",
                self.active_document().map(|_| Message::Reload)
            ),
            nav_button("存檔", "存檔（Ctrl+S）", can_save.then_some(Message::Save)),
            nav_button(
                "改名／移動…",
                "改名或移動這份文件，並更新連到它的連結（F2；只限書庫內的文件）",
                self.can_move()
                    .then_some(Message::Links(LinkMessage::Relocate(
                        RelocateMessage::Start
                    )))
            ),
            self.lock_button(),
            address,
            self.bookmark_button(),
            nav_button("開啟檔案…", "開啟檔案（Ctrl+O）", Some(Message::OpenDialog)),
            nav_button(
                "書庫",
                "管理書庫",
                Some(Message::Library(LibraryMessage::Open))
            ),
            nav_button(
                "書籤",
                "書籤列表",
                Some(Message::Bookmarks(BookmarkMessage::Open(Pane::Bookmarks)))
            ),
            nav_button(
                "閱讀紀錄",
                "閱讀紀錄（Ctrl+H）",
                Some(Message::Bookmarks(BookmarkMessage::Open(Pane::Visits)))
            ),
            nav_button(
                if self.dark {
                    "淺色主題"
                } else {
                    "深色主題"
                },
                "切換主題",
                Some(Message::ToggleTheme)
            ),
        ]
        .spacing(6)
        .align_y(Center);
        container(bar).padding([6, 8]).width(Fill).into()
    }

    fn content(&self) -> Element<'_, Message> {
        let Some(tab) = self.active_tab() else {
            return self.welcome();
        };
        match &tab.content {
            Content::Page(loaded) => {
                let body = editor::view(
                    &loaded.editor,
                    &loaded.document,
                    &loaded.page,
                    tab.locked,
                    Message::Page,
                    Message::Editor,
                    self.backlinks_footer(tab),
                );
                let page = keyed_column([(tab.serial, body)]).height(Fill);
                let page = middle_click(
                    page,
                    Message::MiddleClick(true),
                    Message::MiddleClick(false),
                );
                let mut layers = stack![page].width(Fill).height(Fill);
                if tab.find.open {
                    layers = layers.push(find::bar(&tab.find));
                }
                if let Some(prompt) = &loaded.prompt {
                    let id = tab.id;
                    layers = layers.push(
                        conflict::view(prompt, &tab.title())
                            .map(move |choice| Message::Prompt(id, choice)),
                    );
                }
                layers.into()
            }
            Content::Missing { draft: false } => problem(
                "找不到這份文件",
                "檔案不存在，可能已被移動、改名或刪除。",
                tab,
            ),
            Content::Missing { draft: true } => problem(
                "找不到這份文件",
                "檔案不存在，可能已被移動、改名或刪除。\n\n\
                 這份文件有未存的草稿（上次沒存的編輯），沒有遺失。\
                 檔案回到原路徑時會自動載入並還原草稿；\
                 若檔案已刪除，可在原路徑建立同名的空白檔案，再選「使用我的草稿」。",
                tab,
            ),
            Content::Failed(reason) => problem("無法開啟這份文件", reason, tab),
            Content::Library => self.library_page(),
            Content::Search(page) => self.search_view(page),
            Content::Blank => self.welcome(),
            Content::Bookmarks(pane) => self.bookmark_page(*pane),
        }
    }
}

fn nav_button<'a>(label: &'a str, tip: &'a str, message: Option<Message>) -> Element<'a, Message> {
    let button = button(text(label).size(BAR_TEXT_SIZE))
        .on_press_maybe(message)
        .padding([5, 10])
        .style(button::secondary);
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

pub(super) fn hint<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(text(label).size(12))
        .padding([3, 6])
        .style(container::rounded_box)
        .into()
}

impl Browser {
    fn welcome(&self) -> Element<'_, Message> {
        let mut body = column![
            text(APP_NAME).size(30),
            text("按「開啟檔案…」（Ctrl+O）、把 .md 檔拖進視窗，或在上方網址列輸入路徑。").size(15),
            button(text("開啟檔案…")).on_press(Message::OpenDialog),
        ]
        .spacing(16)
        .align_x(Center);
        if !self.waiting_drafts.is_empty() {
            body = body.push(self.draft_list());
        }
        body = body.push(self.library_summary());
        container(body).center(Fill).padding(24).into()
    }

    fn draft_list(&self) -> Element<'_, Message> {
        let entries = self.waiting_drafts.iter().map(|path| {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.display().to_string(),
            );
            let label = column![
                text(name).size(15),
                text(path.display().to_string()).size(12).style(faded_text),
            ]
            .spacing(2);
            button(label)
                .on_press(Message::FilesChosen(vec![path.clone()]))
                .width(Fill)
                .padding([6, 10])
                .style(button::text)
                .into()
        });
        let list = scrollable(Column::with_children(entries).spacing(2)).height(Shrink);
        column![
            text("未存的草稿").size(18),
            text("這些檔案有上次沒存的編輯，點一下開啟並還原。")
                .size(13)
                .style(faded_text),
            container(list).max_height(320.0),
        ]
        .spacing(8)
        .max_width(640)
        .into()
    }
}

fn problem<'a>(title: &'a str, detail: &'a str, tab: &'a Tab) -> Element<'a, Message> {
    let mut actions = row![].spacing(8);
    if tab.history.can_go_back() {
        actions = actions.push(button(text("回上一頁")).on_press(Message::Back));
    }
    actions = actions.push(
        button(text("重新載入"))
            .on_press(Message::Reload)
            .style(button::secondary),
    );
    let body: Column<'a, Message> = column![
        text(title).size(26),
        text(tab.path().display().to_string())
            .size(14)
            .style(faded_text),
        text(detail).size(15),
        actions,
    ]
    .spacing(14)
    .max_width(720);
    container(body).center(Fill).padding(24).into()
}

pub(super) fn faded_text(theme: &Theme) -> text::Style {
    let base = theme.extended_palette().background.base.text;
    text::Style {
        color: Some(Color { a: 0.65, ..base }),
    }
}

fn bar_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style::default()
        .background(palette.background.weak.color)
        .color(palette.background.weak.text)
}

fn tab_style(theme: &Theme, active: bool) -> container::Style {
    let palette = theme.extended_palette();
    let (background, text) = if active {
        (palette.background.base.color, palette.background.base.text)
    } else {
        (
            palette.background.strong.color,
            palette.background.strong.text,
        )
    };
    container::Style::default()
        .background(background)
        .color(text)
        .border(border::rounded(6))
}
