use iced::widget::{container, opaque, row, text, text_input, tooltip};
use iced::{Center, Element, Fill, Theme, border};

use super::{FindBar, FindMessage, half_input_id};
use crate::browser::Message;
use crate::browser::view::{BAR_TEXT_SIZE, hint};
use crate::theme::{self, Icon, IconShape, Kind};

const INPUT_WIDTH: f32 = 220.0;
const LABEL_WIDTH: f32 = 96.0;
const FLUID_LABEL_WIDTH: f32 = 72.0;
const FLUID_WIDTH: f32 = 404.0;

pub(in crate::browser) fn panel(
    find: &FindBar,
    focused: bool,
    fluid: bool,
) -> Element<'_, Message> {
    let input = text_input("在頁面中尋找", &find.query)
        .id(half_input_id(focused))
        .on_input(|query| Message::Find(FindMessage::Changed(query)))
        .on_submit(Message::Find(FindMessage::Submitted))
        .size(BAR_TEXT_SIZE)
        .padding(5)
        .width(if fluid { Fill } else { INPUT_WIDTH.into() })
        .style(theme::style::input);
    let missing = find.total() == 0;
    let label = text(find.label().unwrap_or_default())
        .size(13)
        .style(move |theme: &Theme| label_style(theme, missing));
    let label_width = if fluid {
        FLUID_LABEL_WIDTH
    } else {
        LABEL_WIDTH
    };
    let steps = (!missing).then_some(());
    let content = row![
        theme::focus_ring(input),
        container(label).center_x(label_width),
        action(
            Icon::ArrowUp,
            "上一處（Shift+Enter、Shift+F3）",
            steps.map(|()| FindMessage::Step { forward: false })
        ),
        action(
            Icon::ArrowDown,
            "下一處（Enter、F3）",
            steps.map(|()| FindMessage::Step { forward: true })
        ),
        action(Icon::Close, "關閉搜尋列（Esc）", Some(FindMessage::Close)),
    ]
    .spacing(4)
    .align_y(Center);
    let panel = container(content).padding([4, 6]).style(panel_style);
    opaque(if fluid {
        panel.max_width(FLUID_WIDTH)
    } else {
        panel
    })
}

fn action(icon: Icon, tip: &str, message: Option<FindMessage>) -> Element<'_, Message> {
    let button = theme::icon_button(icon, IconShape::Small, Kind::Icon)
        .on_press_maybe(message.map(Message::Find));
    tooltip(button, hint(tip), tooltip::Position::Bottom).into()
}

fn label_style(theme: &Theme, missing: bool) -> text::Style {
    let scheme = theme::scheme(theme);
    text::Style {
        color: Some(if missing { scheme.danger } else { scheme.text }),
    }
}

fn panel_style(theme: &Theme) -> container::Style {
    let scheme = theme::scheme(theme);
    container::Style::default()
        .background(scheme.window)
        .color(scheme.text)
        .border(border::rounded(6).color(scheme.border).width(1))
}
