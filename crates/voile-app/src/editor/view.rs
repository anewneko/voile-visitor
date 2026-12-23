use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{self, Binding, KeyPress, Status};
use iced::widget::{column, container, mouse_area, scrollable, space, text};
use iced::{Border, Color, Element, Fill, Theme};
use voile_core::document::{BlockKind, Document, SourceRange};

use super::body::{Body, Session};
use super::click::click;
use super::inline::{self, Look, inline_editor};
use super::session::contained;
use super::{EDITOR_ID, Message, OTHER_EDITOR_ID, PADDING_X, PADDING_Y, State};
use crate::render::{self, DEFAULT_FONT, LINE_HEIGHT, MAX_WIDTH, Page, TEXT_SIZE, Zoom};
use crate::theme;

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

#[expect(
    clippy::too_many_arguments,
    reason = "分頁的各項狀態各自獨立，包成結構只是換個地方列出"
)]
pub(crate) fn view<'a, M: Clone + 'a>(
    state: &'a State,
    document: &'a Document,
    page: &'a Page,
    locked: bool,
    on_page: impl Fn(render::Message) -> M + Clone + 'a,
    on_editor: impl Fn(Message) -> M + Clone + 'a,
    footer: Option<Element<'a, M>>,
    zoom: Zoom,
    focused: bool,
) -> Element<'a, M> {
    let id = if focused { EDITOR_ID } else { OTHER_EDITOR_ID };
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
            frame(empty_hint(locked, zoom).map(on_editor), footer, zoom)
        } else {
            page.view_with_footer(
                on_page,
                move |_, id, rendered| clickable(id, rendered),
                footer,
                zoom,
            )
        };
        return mouse_area(body).into();
    };
    if let Body::Whole(whole) = &session.body {
        let start = session.range.start;
        let sheet = super::whole::view(whole, start, document, page, zoom, id);
        return mouse_area(sheet.map(on_editor.clone()))
            .on_press(on_editor(Message::Focus))
            .into();
    }
    let mut editor = Some(editor(session, document, page, zoom, id).map(on_editor.clone()));
    let body = match Placement::of(document, session.range) {
        Placement::Empty => frame(
            editor.take().unwrap_or_else(|| space().into()),
            footer,
            zoom,
        ),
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
                            .spacing(zoom.scale(render::BLOCK_SPACING))
                            .into()
                    }
                    Placement::After(at) if index == at => column![clickable(id, rendered), take()]
                        .spacing(zoom.scale(render::BLOCK_SPACING))
                        .into(),
                    _ => clickable(id, rendered),
                }
            },
            footer,
            zoom,
        ),
    };
    mouse_area(body).on_press(on_editor(Message::Close)).into()
}

fn frame<'a, M: 'a>(
    content: Element<'a, M>,
    footer: Option<Element<'a, M>>,
    zoom: Zoom,
) -> Element<'a, M> {
    let body = container(content)
        .padding(render::page_padding(zoom))
        .max_width(zoom.scale(MAX_WIDTH));
    let body = match footer {
        Some(footer) => render::with_footer(body, footer, zoom),
        None => body.into(),
    };
    scrollable(container(body).center_x(Fill))
        .width(Fill)
        .height(Fill)
        .into()
}

fn empty_hint<'a>(locked: bool, zoom: Zoom) -> Element<'a, Message> {
    let label = if locked { LOCKED_HINT } else { EMPTY_HINT };
    let hint = container(text(label).size(zoom.scale(TEXT_SIZE)).style(faded))
        .padding([PADDING_Y, PADDING_X])
        .width(Fill);
    click(hint, |_, _| Message::OpenEmpty).into()
}

fn editor<'a>(
    session: &'a Session,
    document: &'a Document,
    page: &'a Page,
    zoom: Zoom,
    id: &'static str,
) -> Element<'a, Message> {
    let content = match &session.body {
        Body::Source(content) => content,
        Body::Inline(inline) => return inline_view(inline, session, document, page, zoom, id),
        Body::Whole(whole) => {
            let start = session.range.start;
            return super::whole::view(whole, start, document, page, zoom, id);
        }
    };
    let editor = iced::widget::text_editor(content)
        .id(id)
        .on_action(Message::Action)
        .font(DEFAULT_FONT)
        .size(zoom.scale(TEXT_SIZE))
        .line_height(LINE_HEIGHT)
        .wrapping(Wrapping::WordOrGlyph)
        .padding([PADDING_Y, PADDING_X])
        .key_binding(bindings)
        .style(style);
    theme::focus_ring(editor).into()
}

fn inline_view<'a>(
    inline: &'a inline::Inline,
    session: &Session,
    document: &Document,
    page: &Page,
    zoom: Zoom,
    id: &'static str,
) -> Element<'a, Message> {
    let heading = contained(document, session.range)
        .iter()
        .find_map(|block| match block.kind() {
            BlockKind::Heading { level } => Some(level),
            _ => None,
        });
    let broken = inline
        .links()
        .iter()
        .map(|link| page.broken().contains(link))
        .collect();
    let colors = page.colors();
    let rule = colors.rule();
    let look = Look {
        colors,
        zoom,
        heading,
        broken,
    };
    let editor: Element<'a, Message> = inline_editor(inline, look, session.pending, inline_message)
        .id(id)
        .into();
    let framed = match heading {
        Some(level) => render::heading_frame(editor, level, zoom, rule),
        None => editor,
    };
    theme::focus_ring(framed).into()
}

fn inline_message(action: inline::Action) -> Message {
    match action {
        inline::Action::Escape => Message::Close,
        inline::Action::Indent { outdent } => Message::Indent { outdent },
        other => Message::Inline(other),
    }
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

pub(super) fn style(theme: &Theme, _status: Status) -> text_editor::Style {
    let scheme = theme::scheme(theme);
    text_editor::Style {
        background: Color {
            a: 0.5,
            ..scheme.window
        }
        .into(),
        border: Border {
            color: scheme.border,
            width: 1.0,
            radius: 6.0.into(),
        },
        placeholder: scheme.muted,
        value: scheme.text,
        selection: scheme.selection,
    }
}

fn faded(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme::scheme(theme).muted),
    }
}
