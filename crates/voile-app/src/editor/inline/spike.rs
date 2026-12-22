use std::time::{Duration, Instant};

use iced::widget::{column, container, text};
use iced::{Element, Length, Theme};

use super::spans::Colors;
use super::state::{Action, Inline};
use super::widget::inline_editor;
use crate::render::{self, mono_font};
use crate::theme;

const SAMPLE: &str = "行內所見即所得原型：這段有**粗體文字**、*斜體 italic*、`inline code`、\
[連結文字](https://example.com) 與 English mixed 中文混排。試試注音輸入、Ctrl+←／→、\
Shift 選取、Ctrl+Z 復原。";

struct Spike {
    inline: Inline,
    last: Duration,
}

pub(crate) fn run() -> iced::Result {
    render::load_fonts();
    iced::application(
        || Spike {
            inline: Inline::new(SAMPLE),
            last: Duration::ZERO,
        },
        update,
        view,
    )
    .title("voile-visitor 行內所見即所得原型（WP I0）")
    .theme(|_: &Spike| theme::theme(false))
    .default_font(render::ui_font())
    .run()
}

fn update(spike: &mut Spike, action: Action) {
    let started = Instant::now();
    spike.inline.perform(action);
    spike.last = started.elapsed();
}

fn view(spike: &Spike) -> Element<'_, Action> {
    let colors = Colors::of(&theme::theme(false));
    let editor = container(inline_editor(&spike.inline, |action| action).colors(colors))
        .padding(12)
        .width(Length::Fixed(640.0))
        .style(theme::style::card);
    let source = text(format!("原始文字：\n{}", spike.inline.source()))
        .font(mono_font())
        .size(13);
    let status = text(format!(
        "游標（原始位元組）：{}　組字中：{}　上一個動作：{} µs",
        spike.inline.cursor(),
        spike.inline.is_composing(),
        spike.last.as_micros()
    ))
    .size(13)
    .style(theme::style::muted);
    container(column![editor, status, source].spacing(16))
        .padding(24)
        .style(|theme: &Theme| theme::style::window(theme))
        .into()
}
