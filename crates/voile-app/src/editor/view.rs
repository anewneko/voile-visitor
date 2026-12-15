use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{self, Binding, KeyPress, Status};
use iced::widget::{column, container, mouse_area, scrollable, space, text};
use iced::{Border, Color, Element, Fill, Theme};
use voile_core::document::{Document, SourceRange};

use super::click::click;
use super::{EDITOR_ID, Message, PADDING_X, PADDING_Y, Session, State};
use crate::render::{self, DEFAULT_FONT, LINE_HEIGHT, MAX_WIDTH, Page, TEXT_SIZE};

const EMPTY_HINT: &str = "空白文件，點這裡開始輸入";
const LOCKED_HINT: &str = "空白文件。此分頁已鎖定編輯（Ctrl+E 解除）";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    Replace { first: usize, last: usize },
    Before(usize),
    After(usize),
    Empty,
}

impl Placement {
    pub(super) fn of(document: &Document, range: SourceRange) -> Self {
        let blocks = document.blocks();
        let first = blocks.partition_point(|block| block.range().start < range.start);
        let last = blocks.partition_point(|block| block.range().start < range.end);
        if first < last {
            Self::Replace { first, last }
        } else if first < blocks.len() {
            Self::Before(first)
        } else if blocks.is_empty() {
            Self::Empty
        } else {
            Self::After(blocks.len() - 1)
        }
    }

    pub(super) fn index(self) -> usize {
        match self {
            Self::Replace { first, .. } => first,
            Self::Before(index) | Self::After(index) => index,
            Self::Empty => 0,
        }
    }
}

pub(crate) fn view<'a, M: Clone + 'a>(
    state: &'a State,
    document: &'a Document,
    page: &'a Page,
    locked: bool,
    on_page: impl Fn(render::Message) -> M + Clone + 'a,
    on_editor: impl Fn(Message) -> M + Clone + 'a,
    footer: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let open = on_editor.clone();
    let clickable = move |id, rendered| {
        let open = open.clone();
        click(container(rendered).width(Fill), move |at, size| {
            open(Message::Open {
                block: id,
                at,
                size,
            })
        })
        .into()
    };
    let Some(session) = &state.session else {
        let body = if page.len() == 0 {
            frame(empty_hint(locked).map(on_editor), footer)
        } else {
            page.view_with_footer(
                on_page,
                move |_, id, rendered| clickable(id, rendered),
                footer,
            )
        };
        return mouse_area(body).into();
    };
    let mut editor = Some(editor(session).map(on_editor.clone()));
    let body = match Placement::of(document, session.range) {
        Placement::Empty => frame(editor.take().unwrap_or_else(|| space().into()), footer),
        placement => page.view_with_footer(
            on_page,
            move |index, id, rendered| {
                let mut take = || editor.take().unwrap_or_else(|| space().into());
                match placement {
                    Placement::Replace { first, .. } if index == first => take(),
                    Placement::Replace { first, last } if (first..last).contains(&index) => {
                        space().height(0).into()
                    }
                    Placement::Before(at) if index == at => {
                        column![take(), clickable(id, rendered)]
                            .spacing(render::BLOCK_SPACING)
                            .into()
                    }
                    Placement::After(at) if index == at => column![clickable(id, rendered), take()]
                        .spacing(render::BLOCK_SPACING)
                        .into(),
                    _ => clickable(id, rendered),
                }
            },
            footer,
        ),
    };
    mouse_area(body).on_press(on_editor(Message::Close)).into()
}

fn frame<'a, M: 'a>(content: Element<'a, M>, footer: Option<Element<'a, M>>) -> Element<'a, M> {
    let body = container(content).padding([32, 40]).max_width(MAX_WIDTH);
    let body = match footer {
        Some(footer) => render::with_footer(body, footer),
        None => body.into(),
    };
    scrollable(container(body).center_x(Fill))
        .width(Fill)
        .height(Fill)
        .into()
}

fn empty_hint<'a>(locked: bool) -> Element<'a, Message> {
    let label = if locked { LOCKED_HINT } else { EMPTY_HINT };
    let hint = container(text(label).size(TEXT_SIZE).style(faded))
        .padding([PADDING_Y, PADDING_X])
        .width(Fill);
    click(hint, |_, _| Message::OpenEmpty).into()
}

fn editor(session: &Session) -> Element<'_, Message> {
    iced::widget::text_editor(&session.content)
        .id(EDITOR_ID)
        .on_action(Message::Action)
        .font(DEFAULT_FONT)
        .size(TEXT_SIZE)
        .line_height(LINE_HEIGHT)
        .wrapping(Wrapping::WordOrGlyph)
        .padding([PADDING_Y, PADDING_X])
        .key_binding(bindings)
        .style(style)
        .into()
}

pub(super) fn bindings(key: KeyPress) -> Option<Binding<Message>> {
    let focused = matches!(key.status, Status::Focused { .. });
    if focused && key.key == Key::Named(Named::Escape) {
        return Some(Binding::Custom(Message::Close));
    }
    let word = focused && key.modifiers.command() && !key.modifiers.alt();
    match key.key {
        Key::Named(Named::Backspace) if word => {
            return Some(Binding::Custom(Message::DeleteWord { backward: true }));
        }
        Key::Named(Named::Delete) if word => {
            return Some(Binding::Custom(Message::DeleteWord { backward: false }));
        }
        Key::Named(Named::Tab) if focused && !key.modifiers.command() && !key.modifiers.alt() => {
            return Some(Binding::Custom(Message::Indent {
                outdent: key.modifiers.shift(),
            }));
        }
        _ => {}
    }
    Binding::from_key_press(key)
}

fn style(theme: &Theme, status: Status) -> text_editor::Style {
    let palette = theme.extended_palette();
    let accent = match status {
        Status::Focused { .. } => palette.primary.weak.color,
        _ => palette.background.strong.color,
    };
    text_editor::Style {
        background: Color {
            a: 0.5,
            ..palette.background.weak.color
        }
        .into(),
        border: Border {
            color: accent,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..text_editor::default(theme, status)
    }
}

fn faded(theme: &Theme) -> text::Style {
    let base = theme.extended_palette().background.base.text;
    text::Style {
        color: Some(Color { a: 0.5, ..base }),
    }
}
