use iced::widget::text_editor::{Binding, KeyPress};
use iced::widget::{
    button, column, container, markdown, mouse_area, row, scrollable, space, text, text_editor,
};
use iced::{Element, Fill, Font, Theme, keyboard, mouse};

use crate::{App, Block, DEFAULT_FONT, EDITOR_ID, Message};

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        column![self.toolbar(), self.body(), self.status_bar()]
            .spacing(8)
            .padding(8)
            .into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let raw_label = if self.raw.is_some() {
            "回到區塊模式"
        } else {
            "全文原始碼模式"
        };
        row![
            button("← 上一頁").on_press_maybe(self.history.can_go_back().then_some(Message::Back)),
            button("下一頁 →")
                .on_press_maybe(self.history.can_go_forward().then_some(Message::Forward)),
            button(raw_label).on_press(Message::ToggleRaw),
            text(self.path.display().to_string()).size(14),
        ]
        .spacing(8)
        .align_y(iced::Center)
        .into()
    }

    fn body(&self) -> Element<'_, Message> {
        if let Some(raw) = &self.raw {
            return text_editor(raw)
                .on_action(Message::RawAction)
                .height(Fill)
                .into();
        }
        let settings = markdown::Settings::with_style(markdown::Style {
            font: DEFAULT_FONT,
            ..markdown::Style::from(&Theme::Light)
        });
        let blocks = self
            .blocks
            .iter()
            .enumerate()
            .map(|(index, block)| self.block(index, block, &settings));
        scrollable(column(blocks).spacing(12).padding(16))
            .height(Fill)
            .into()
    }

    fn block<'a>(
        &'a self,
        index: usize,
        block: &'a Block,
        settings: &markdown::Settings,
    ) -> Element<'a, Message> {
        if let Some(editing) = self
            .editing
            .as_ref()
            .filter(|editing| editing.index == index)
        {
            return column![
                text_editor(&editing.content)
                    .id(EDITOR_ID)
                    .on_action(Message::EditorAction)
                    .key_binding(escape_commits),
                row![
                    button("完成（Esc）").on_press(Message::Commit),
                    button("取消").on_press(Message::Cancel),
                    space::horizontal(),
                    text(format!("區塊 {index}")).size(12),
                ]
                .spacing(8),
            ]
            .spacing(4)
            .into();
        }
        let rendered: Element<'a, Message> = if block.items.is_empty() {
            text(&self.doc.source[block.range.clone()])
                .font(Font::MONOSPACE)
                .into()
        } else {
            markdown::view(&block.items, *settings).map(Message::Link)
        };
        mouse_area(container(rendered).id(format!("block-{index}")).width(Fill))
            .on_press(Message::Edit(index))
            .interaction(mouse::Interaction::Text)
            .into()
    }

    fn status_bar(&self) -> Element<'_, Message> {
        let state = if self.doc.source == self.doc.disk {
            "與磁碟原檔逐位元組相同"
        } else {
            "已修改（僅在記憶體，未存檔）"
        };
        let summary = format!(
            "{} 個區塊・{} 行・{}・切分＋解析 {:.1} ms",
            self.blocks.len(),
            self.line_count,
            state,
            self.parse_time.as_secs_f64() * 1000.0,
        );
        column![text(summary).size(13), text(&self.status).size(13)]
            .spacing(2)
            .into()
    }
}

fn escape_commits(key_press: KeyPress) -> Option<Binding<Message>> {
    if key_press.key == keyboard::Key::Named(keyboard::key::Named::Escape) {
        return Some(Binding::Custom(Message::Commit));
    }
    Binding::from_key_press(key_press)
}
