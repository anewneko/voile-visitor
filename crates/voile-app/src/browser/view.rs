use iced::widget::{
    Column, column, container, keyed_column, responsive, row, scrollable, stack, text, text_input,
    tooltip,
};
use iced::{Center, Element, Fill, Right, Shrink, Theme, padding};
use voile_core::link::History;

use super::create::CreateMessage;
use super::find;
use super::middle_click::middle_click;
use super::mode::Mode;
use super::settings::{Section, SettingsMessage, TAGLINE};
use super::tab::{Content, Tab};
use super::{APP_NAME, Browser, JAPANESE_NAME, Message, artwork, zoom};
use crate::theme::{self, Icon, IconShape, Kind, Shape};
use crate::{conflict, editor, render};

pub(super) const BAR_TEXT_SIZE: f32 = 14.0;
const BARS_TOP: f32 = 8.0;
const WELCOME_PADDING: f32 = 24.0;
const LOGO_CLEARANCE: f32 = 14.0;
const CREATE_HINT: &str = "選位置與檔名，建立空白的 Markdown 檔案並開始編輯（Ctrl+N）";
pub(super) const LOGO_ID: &str = "welcome-logo";
pub(super) const WELCOME_ID: &str = "welcome";
pub(super) const WELCOME_PAGE_ID: &str = "welcome-page";

impl Browser {
    pub(crate) fn view(&self) -> Element<'_, Message> {
        let reading = container(self.reading_area())
            .width(Fill)
            .height(Fill)
            .style(theme::style::reading);
        let reading = zoom::wheel(reading, self.modifiers.command());
        let mut workspace = row![];
        if self.sidebar.is_shown() {
            workspace = workspace.push(self.sidebar_view());
        }
        let workspace = workspace.push(reading).height(Fill);
        let layout = column![self.tab_bar(), self.toolbar(), workspace, self.status_bar()];
        let window = container(layout.width(Fill).height(Fill)).style(theme::style::window);
        let mut layers = stack![window].width(Fill).height(Fill);
        if let Some(dialog) = self.dialog_view() {
            layers = layers.push(dialog);
        }
        self.with_tree_focus(layers)
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let history = self.active_tab().map(|tab| &tab.history);
        let can_back = history.is_some_and(History::can_go_back);
        let can_forward = history.is_some_and(History::can_go_forward);
        let address = text_input("輸入檔案路徑或搜尋書庫，按 Enter", &self.address)
            .id(Self::address_id())
            .on_input(Message::AddressChanged)
            .on_submit(Message::AddressSubmitted)
            .size(BAR_TEXT_SIZE)
            .padding(6)
            .style(theme::style::input);
        let bar = row![
            self.sidebar_button(),
            nav_button(
                Icon::Back,
                "上一頁（Alt+←）",
                can_back.then_some(Message::Back)
            ),
            nav_button(
                Icon::Forward,
                "下一頁（Alt+→）",
                can_forward.then_some(Message::Forward)
            ),
            self.with_completion(theme::focus_ring(address)),
            self.bookmark_button(),
            self.more_button(),
        ]
        .spacing(6)
        .align_y(Center);
        container(bar).padding([6, 8]).width(Fill).into()
    }

    pub(super) fn reading<'a>(&'a self, tab: &'a Tab, focused: bool) -> Element<'a, Message> {
        let mut reading = column![];
        let bars: Vec<_> = [
            self.tag_bar(tab),
            self.image_bar_of(tab).filter(|_| tab.mode != Mode::Source),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !bars.is_empty() {
            reading = reading.push(Column::with_children(bars).padding(padding::top(BARS_TOP)));
        }
        let reading = reading.push(self.content_of(tab, focused));
        reading.width(Fill).height(Fill).into()
    }

    fn content_of<'a>(&'a self, tab: &'a Tab, focused: bool) -> Element<'a, Message> {
        match &tab.content {
            Content::Page(loaded) => {
                let body = editor::view(
                    &loaded.editor,
                    &loaded.document,
                    &loaded.page,
                    tab.is_locked(),
                    Message::Page,
                    Message::Editor,
                    self.backlinks_footer(tab)
                        .filter(|_| tab.mode != Mode::Source),
                    self.zoom_level(),
                    focused,
                );
                let page = keyed_column([(tab.serial, body)]).height(Fill);
                let page = middle_click(
                    page,
                    Message::MiddleClick(true),
                    Message::MiddleClick(false),
                );
                let page = self.with_context_menu(page.into(), focused);
                let split = self.split.is_some();
                let mut corner = column![].spacing(6).align_x(Right);
                if tab.find.open {
                    corner = corner.push(find::panel(&tab.find, focused, split));
                }
                let corner = corner.push(Self::mode_switch(tab));
                let corner = container(corner)
                    .width(Fill)
                    .align_x(Right)
                    .padding([8, if split { 12 } else { 24 }]);
                let layers = stack![page, corner].width(Fill).height(Fill);
                if let Some(prompt) = &loaded.prompt {
                    let id = tab.id;
                    return layers
                        .push(
                            conflict::view(prompt, &tab.title(), self.zoom_level(), split)
                                .map(move |choice| Message::Prompt(id, choice)),
                        )
                        .into();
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
                 這份文件有未存的草稿（上次未存的變更），沒有遺失。\
                 檔案回到原路徑時會自動載入並還原草稿；\
                 若檔案已刪除，可在原路徑建立同名的空白檔案，再選「使用我的草稿」。",
                tab,
            ),
            Content::Failed(reason) => problem("無法開啟這份文件", reason, tab),
            Content::Blank => self.welcome(),
        }
    }
}

fn nav_button(icon: Icon, tip: &str, message: Option<Message>) -> Element<'_, Message> {
    let button = theme::icon_button(icon, IconShape::Medium, Kind::Icon).on_press_maybe(message);
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

pub(super) fn hint<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(text(label).size(12))
        .padding([3, 6])
        .style(theme::style::tooltip)
        .into()
}

impl Browser {
    pub(super) fn welcome(&self) -> Element<'_, Message> {
        responsive(|size| self.welcome_within(size.width - 2.0 * WELCOME_PADDING)).into()
    }

    fn welcome_within(&self, available: f32) -> Element<'_, Message> {
        let create = theme::button_with(Icon::Document, "新增檔案…", Shape::Large, Kind::Secondary)
            .on_press(Message::Create(CreateMessage::Choose));
        let mut body = column![
            column![
                container(artwork::logo(self.dark, available)).id(LOGO_ID),
                text(JAPANESE_NAME).size(13).style(faded_text),
            ]
            .spacing(LOGO_CLEARANCE)
            .align_x(Center),
            text(TAGLINE).size(17).font(render::heading_font()),
            text("按「開啟檔案…」（Ctrl+O）、把 .md 檔拖進視窗，或在上方網址列輸入路徑。").size(15),
            row![
                theme::button_with(Icon::OpenFile, "開啟檔案…", Shape::Large, Kind::Primary)
                    .on_press(Message::OpenDialog),
                tooltip(create, hint(CREATE_HINT), tooltip::Position::Bottom),
            ]
            .spacing(12),
        ]
        .spacing(16)
        .align_x(Center);
        let mut sections = column![].spacing(16).max_width(640);
        if !self.waiting_drafts.is_empty() {
            sections = sections.push(self.draft_list());
        }
        body = body.push(sections.push(self.library_summary()));
        let about = theme::button(format!("關於 {APP_NAME}（F1）"), Shape::Small, Kind::Text)
            .on_press(Message::Settings(SettingsMessage::Open(Section::About)));
        body = body.push(about);
        let page = container(body).center_x(Fill).padding(WELCOME_PADDING);
        container(scrollable(page).height(Shrink).id(WELCOME_PAGE_ID))
            .id(WELCOME_ID)
            .center_y(Fill)
            .into()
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
            theme::shaped(label, Shape::Menu, Kind::Text)
                .on_press(Message::FilesChosen(vec![path.clone()]))
                .width(Fill)
                .into()
        });
        let list = scrollable(Column::with_children(entries).spacing(2)).height(Shrink);
        column![
            text("未存的草稿").size(18),
            text("這些檔案有上次未存的變更，點一下開啟並還原。")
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
        actions = actions
            .push(theme::button("回上一頁", Shape::Medium, Kind::Primary).on_press(Message::Back));
    }
    actions = actions.push(
        theme::button_with(Icon::Reload, "重新載入", Shape::Medium, Kind::Secondary)
            .on_press(Message::Reload),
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
    theme::style::muted(theme)
}
