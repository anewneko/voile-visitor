use iced::widget::{button, column, container, row, text};
use iced::{Center, Element, Fill, Task, Theme};
use voile_core::document::Document;

use super::{DEFAULT_FONT, Page, PageLayout};

pub(crate) const SAMPLE: &str = include_str!("showcase.md");

pub(crate) fn run() -> iced::Result {
    iced::application(Showcase::new, Showcase::update, Showcase::view)
        .title("ヴワルビジター：渲染預覽")
        .theme(Showcase::theme)
        .default_font(DEFAULT_FONT)
        .window_size((1000.0, 800.0))
        .run()
}

pub(crate) struct Showcase {
    page: Page,
    dark: bool,
    status: String,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Page(super::Message),
    ToggleTheme,
    Locate,
    Located(PageLayout),
    Jump(usize),
}

impl Showcase {
    pub(crate) fn new() -> Self {
        let document = Document::new(SAMPLE);
        Self {
            page: Page::new(&document, &Theme::Light),
            dark: false,
            status: "點連結後，這裡會顯示連結目標".to_owned(),
        }
    }

    pub(crate) fn theme(&self) -> Theme {
        if self.dark { Theme::Dark } else { Theme::Light }
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Page(super::Message::LinkClicked(target)) => {
                self.status = format!("點擊連結：{target}");
            }
            Message::ToggleTheme => {
                self.dark = !self.dark;
                self.page.set_theme(&self.theme());
            }
            Message::Locate => return self.page.measure().map(Message::Located),
            Message::Located(layout) => self.status = describe(&self.page, &layout),
            Message::Jump(index) => return self.page.scroll_to_block(index, 0.0),
        }
        Task::none()
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        let last = self.page.len().saturating_sub(1);
        let toolbar = row![
            button(if self.dark {
                "淺色主題"
            } else {
                "深色主題"
            })
            .on_press(Message::ToggleTheme),
            button("目前位置").on_press(Message::Locate),
            button("跳到中間的區塊").on_press(Message::Jump(last / 2)),
            button("跳到最後一個區塊").on_press(Message::Jump(last)),
            text(&self.status).size(14),
        ]
        .spacing(8)
        .align_y(Center);
        column![
            container(toolbar).padding(8),
            self.page.view().map(Message::Page)
        ]
        .width(Fill)
        .height(Fill)
        .into()
    }
}

fn describe(page: &Page, layout: &PageLayout) -> String {
    match layout.top_block() {
        Some((index, offset)) => format!(
            "頂端是第 {index} 個區塊（{:?}），區塊內偏移 {offset:.0} px；共 {} 個區塊，捲動 {:.0} px",
            page.block_id(index),
            page.len(),
            layout.scroll_y,
        ),
        None => "頁面沒有區塊".to_owned(),
    }
}
