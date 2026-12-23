use iced::advanced::text::Highlighter;
use iced::advanced::text::highlighter::Format;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{self, Action, Content, Cursor, Edit, Status, TextEditor};
use iced::widget::{container, operation, scrollable};
use iced::{Border, Color, Element, Fill, Task, Theme};
use std::ops::Range;
use std::sync::Arc;
use voile_core::document::{Document, SourceRange};

use super::body::{Body, Session};
use super::history::{Change, Kind};
use super::position;
use super::session::content_start;
use super::view::{bindings, style};
use super::{EDITOR_ID, Message, PADDING_X, PADDING_Y, State, word};
use crate::render::{self, CODE_SIZE, LINE_HEIGHT, MAX_WIDTH, Page, Spacing, Zoom};

#[expect(
    clippy::struct_excessive_bools,
    reason = "原型：各種做法獨立開關，方便量測比較"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Whole {
    pub(crate) at: usize,
    pub(crate) inner_scroll: bool,
    pub(crate) deferred: bool,
    pub(crate) chunked: bool,
    pub(crate) primed: bool,
    pub(crate) face: WholeFace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum WholeFace {
    #[default]
    Mono,
    Mixed,
}

struct WideRuns {
    line: usize,
}

impl Highlighter for WideRuns {
    type Settings = ();
    type Highlight = ();
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, ())>;

    fn new(_settings: &Self::Settings) -> Self {
        Self { line: 0 }
    }

    fn update(&mut self, _settings: &Self::Settings) {}

    fn change_line(&mut self, line: usize) {
        self.line = self.line.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.line += 1;
        if line.is_ascii() {
            return Vec::new().into_iter();
        }
        render::segments(line, Spacing::Narrow)
            .filter_map(|(range, wide)| wide.then_some((range, ())))
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

const CHUNK: usize = 16 * 1024;

fn chunked(mut content: Content, text: &str) -> Content {
    let mut rest = text;
    while !rest.is_empty() {
        let cut = rest.get(CHUNK.min(rest.len())..).map_or_else(
            || rest.ceil_char_boundary(CHUNK.min(rest.len())),
            |_| CHUNK.min(rest.len()),
        );
        let cut = rest[cut..].find('\n').map_or(rest.len(), |at| cut + at + 1);
        content.perform(Action::Edit(Edit::Paste(Arc::new(rest[..cut].to_owned()))));
        rest = &rest[cut..];
    }
    content
}

impl State {
    pub(super) fn whole(
        &mut self,
        document: &mut Document,
        page: &mut Page,
        message: &Message,
    ) -> Option<(Task<Message>, bool)> {
        if let Message::OpenWhole(whole) = message {
            self.history.seal();
            let range = SourceRange::new(content_start(document), document.source().len());
            let text = &document.source()[range.to_range()];
            let prepared = match self.session.take() {
                Some(Session {
                    body: Body::Source(content),
                    whole: Some(Whole { primed: true, .. }),
                    ..
                }) => content,
                _ => Content::new(),
            };
            let mut content = if whole.primed {
                prepared
            } else if whole.chunked {
                chunked(prepared, text)
            } else {
                Content::with_text(text)
            };
            let lines = position::lines(&content);
            content.move_to(Cursor {
                position: position::position_at(&lines, whole.at.saturating_sub(range.start)),
                selection: None,
            });
            self.session = Some(Session {
                range,
                body: Body::Source(content),
                pending: None,
                whole: Some(*whole),
            });
            return Some((operation::focus(EDITOR_ID), false));
        }
        let whole = self.session.as_ref()?.whole?;
        let Message::Action(action) = message else {
            return None;
        };
        let changed = self.act_whole(document, action.clone());
        if changed {
            if !whole.deferred {
                page.sync(document);
            }
            self.modified = document.source() != self.baseline;
        }
        Some((Task::none(), changed))
    }

    fn act_whole(&mut self, document: &mut Document, action: Action) -> bool {
        let Some((range, content)) = self.source_body() else {
            return false;
        };
        let Action::Edit(edit) = action else {
            word::perform(content, action);
            self.history.seal();
            return false;
        };
        let ending = document.line_ending();
        let edit = match edit {
            Edit::Enter => Edit::Paste(Arc::new(ending.normalize("\n").into_owned())),
            Edit::Paste(text) => Edit::Paste(Arc::new(ending.normalize(&text).into_owned())),
            other => other,
        };
        let cursor = content.cursor();
        let caret = cursor.selection.is_none();
        let kind = match &edit {
            Edit::Insert(_) if caret => Kind::Typing,
            Edit::Backspace | Edit::Delete if caret => Kind::Deleting,
            _ => Kind::Other,
        };
        let lines = position::lines(content);
        let cursor_before = range.start + position::offset_of(&lines, cursor.position);
        content.perform(Action::Edit(edit));
        let raw = content.text();
        let old = &document.source()[range.to_range()];
        let diff = position::diff(old, &raw);
        if diff.start == diff.old_end && diff.start == diff.new_end {
            return false;
        }
        let at = range.start + diff.start;
        let removed = old[diff.start..diff.old_end].to_owned();
        let inserted = raw[diff.start..diff.new_end].to_owned();
        let after = position::offset_of(&position::lines(content), content.cursor().position);
        let cursor_after = range.start + after;
        document
            .replace_range(SourceRange::new(at, at + removed.len()), &inserted)
            .expect("範圍取自編輯框文字，必在字元邊界");
        let end = range.end - removed.len() + inserted.len();
        self.history.record(Change {
            at,
            removed,
            inserted,
            cursor_before,
            cursor_after,
            kind,
        });
        if let Some(session) = &mut self.session {
            session.range = SourceRange::new(range.start, end);
        }
        true
    }
}

pub(super) fn view<'a>(
    whole: &Whole,
    session: &'a Session,
    zoom: Zoom,
    id: &'static str,
) -> Element<'a, Message> {
    let Body::Source(content) = &session.body else {
        return iced::widget::space().into();
    };
    let editor = iced::widget::text_editor(content)
        .id(id)
        .on_action(Message::Action)
        .font(render::mono_font())
        .size(zoom.scale(CODE_SIZE))
        .line_height(LINE_HEIGHT)
        .wrapping(Wrapping::WordOrGlyph)
        .padding([PADDING_Y, PADDING_X])
        .key_binding(bindings)
        .style(bare);
    if whole.face == WholeFace::Mixed {
        let editor = editor.highlight_with::<WideRuns>((), |(), _| Format {
            color: None,
            font: Some(render::DEFAULT_FONT),
        });
        return framed(whole, editor, zoom);
    }
    framed(whole, editor, zoom)
}

fn bare(theme: &Theme, status: Status) -> text_editor::Style {
    text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        ..style(theme, status)
    }
}

fn framed<'a, H: Highlighter>(
    whole: &Whole,
    editor: TextEditor<'a, H, Message>,
    zoom: Zoom,
) -> Element<'a, Message> {
    if whole.inner_scroll {
        return container(
            container(editor.height(Fill))
                .padding(render::page_padding(zoom))
                .max_width(zoom.scale(MAX_WIDTH)),
        )
        .center_x(Fill)
        .height(Fill)
        .into();
    }
    let body = container(editor)
        .padding(render::page_padding(zoom))
        .max_width(zoom.scale(MAX_WIDTH));
    scrollable(container(body).center_x(Fill))
        .width(Fill)
        .height(Fill)
        .into()
}
