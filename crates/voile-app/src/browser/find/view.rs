use iced::widget::{button, container, opaque, row, text, text_input, tooltip};
use iced::{Center, Element, Fill, Right, Theme, border};

use super::{FindBar, FindMessage, input_id};
use crate::browser::Message;
use crate::browser::view::{BAR_TEXT_SIZE, hint};

const INPUT_WIDTH: f32 = 220.0;
const LABEL_WIDTH: f32 = 96.0;

pub(in crate::browser) fn bar(find: &FindBar) -> Element<'_, Message> {
    let input = text_input("在頁面中尋找", &find.query)
        .id(input_id())
        .on_input(|query| Message::Find(FindMessage::Changed(query)))
        .on_submit(Message::Find(FindMessage::Submitted))
        .size(BAR_TEXT_SIZE)
        .padding(5)
        .width(INPUT_WIDTH);
    let missing = find.total() == 0;
    let label = text(find.label().unwrap_or_default())
        .size(13)
        .style(move |theme: &Theme| label_style(theme, missing));
    let steps = (!missing).then_some(());
    let content = row![
        input,
        container(label).width(LABEL_WIDTH).center_x(LABEL_WIDTH),
        action(
            "↑",
            "上一處（Shift+Enter、Shift+F3）",
            steps.map(|()| FindMessage::Step { forward: false })
        ),
        action(
            "↓",
            "下一處（Enter、F3）",
            steps.map(|()| FindMessage::Step { forward: true })
        ),
        action("×", "關閉搜尋列（Esc）", Some(FindMessage::Close)),
    ]
    .spacing(4)
    .align_y(Center);
    let panel = container(content).padding([4, 6]).style(panel_style);
    container(opaque(panel))
        .width(Fill)
        .align_x(Right)
        .padding([8, 24])
        .into()
}

fn action<'a>(label: &'a str, tip: &'a str, message: Option<FindMessage>) -> Element<'a, Message> {
    let button = button(text(label).size(BAR_TEXT_SIZE))
        .on_press_maybe(message.map(Message::Find))
        .padding([3, 8])
        .style(button::text);
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

fn label_style(theme: &Theme, missing: bool) -> text::Style {
    let palette = theme.extended_palette();
    text::Style {
        color: Some(if missing {
            palette.danger.base.color
        } else {
            palette.background.base.text
        }),
    }
}

fn panel_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style::default()
        .background(palette.background.base.color)
        .color(palette.background.base.text)
        .border(
            border::rounded(6)
                .color(palette.background.strong.color)
                .width(1),
        )
}
