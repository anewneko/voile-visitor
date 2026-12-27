mod body;
mod click;
mod conceal;
mod edit;
mod history;
mod indent;
mod inline;
mod position;
mod retext;
mod session;
mod task;
mod view;
mod whole;
mod word;

#[cfg(test)]
mod tests;

use iced::widget::operation;
use iced::widget::text_editor::Action;
use iced::{Point, Rectangle, Size, Task};
use voile_core::document::{Block, BlockId, Document, SourceRange};

use crate::render::{Context, Page};
use body::{Body, Session};
use history::History;
use view::Placement;

pub(crate) use view::view;
pub(crate) use word::is_cjk;

#[cfg(test)]
pub(crate) fn line_count(text: &str) -> usize {
    position::lines_of(text).len()
}

pub(crate) const EDITOR_ID: &str = "voile-block-editor";
const OTHER_EDITOR_ID: &str = "voile-block-editor-other";

pub(crate) fn other_id() -> iced::widget::Id {
    iced::widget::Id::new(OTHER_EDITOR_ID)
}

const PADDING_X: f32 = 8.0;
const PADDING_Y: f32 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Message {
    Open {
        block: BlockId,
        at: Point,
        size: Size,
    },
    OpenEmpty,
    ClickAt {
        at: Point,
        size: Size,
        editor: Rectangle,
    },
    Action(Action),
    Inline(inline::Action),
    DeleteWord {
        backward: bool,
    },
    Indent {
        outdent: bool,
    },
    Close,
    Undo,
    Redo,
    ToggleTask {
        block: BlockId,
        at: usize,
    },
    Retext(String),
    TogglePrivate,
    PageKey {
        down: bool,
        select: bool,
    },
    MoveRows {
        rows: u16,
        down: bool,
        select: bool,
    },
    Focus,
}

impl Message {
    pub(crate) fn changes_text(&self) -> bool {
        match self {
            Self::Close
            | Self::ClickAt { .. }
            | Self::PageKey { .. }
            | Self::MoveRows { .. }
            | Self::Focus => false,
            Self::Action(action) => action.is_edit(),
            Self::Inline(action) => action.is_edit(),
            _ => true,
        }
    }
}

pub(crate) struct State {
    session: Option<Session>,
    history: History,
    baseline: String,
    modified: bool,
    context: (Option<u64>, Context),
}

#[derive(Default)]
struct Step {
    task: Option<Task<Message>>,
    changed: bool,
    reveal: bool,
}

impl Step {
    fn changed() -> Self {
        Self {
            changed: true,
            ..Self::default()
        }
    }

    fn moved() -> Self {
        Self {
            reveal: true,
            ..Self::default()
        }
    }
}

impl State {
    pub(crate) fn new(document: &Document) -> Self {
        Self {
            session: None,
            history: History::default(),
            baseline: document.source().to_owned(),
            modified: false,
            context: (None, Context::default()),
        }
    }

    pub(crate) fn is_modified(&self) -> bool {
        self.modified
    }

    pub(crate) fn mark_saved(&mut self, saved: &str, document: &Document) {
        saved.clone_into(&mut self.baseline);
        self.sync_modified(document);
    }

    pub(crate) fn is_editing(&self) -> bool {
        self.session.is_some()
    }

    pub(crate) fn sync_modified(&mut self, document: &Document) {
        self.modified = document.source() != self.baseline;
    }

    pub(crate) fn cursor(&self) -> Option<usize> {
        let session = self.session.as_ref()?;
        if matches!(&session.body, Body::Whole(whole) if !whole.touched) {
            return None;
        }
        Some(session.range.start + session.offset())
    }

    pub(crate) fn resume(
        &mut self,
        document: &Document,
        page: &Page,
        cursor: usize,
    ) -> Task<Message> {
        self.refresh_context(page);
        let range = session::settle(document, around(document, cursor), cursor);
        self.start(document, range, Some(cursor));
        operation::focus(EDITOR_ID)
    }

    #[cfg(test)]
    pub(crate) fn editing(
        &self,
    ) -> Option<(SourceRange, String, iced::widget::text_editor::Cursor)> {
        self.session.as_ref().map(|session| {
            let (position, selection) = session.cursor();
            let cursor = iced::widget::text_editor::Cursor {
                position,
                selection,
            };
            (session.range, session.text(), cursor)
        })
    }

    #[cfg(test)]
    pub(crate) fn pending_click(&self) -> Option<Point> {
        self.session.as_ref().and_then(|session| session.pending)
    }

    pub(crate) fn is_inline(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| !session.is_source())
    }

    fn refresh_context(&mut self, page: &Page) {
        if self.context.0 != Some(page.revision()) {
            self.context = (Some(page.revision()), page.context().clone());
        }
    }

    pub(crate) fn update(
        &mut self,
        document: &mut Document,
        page: &mut Page,
        message: Message,
    ) -> (Task<Message>, bool) {
        self.refresh_context(page);
        if self.is_whole() {
            return self.update_whole(document, page, message);
        }
        let before = self.placement(document);
        let step = match message {
            Message::Open { block, at, size } => self.open(document, block, at, size),
            Message::OpenEmpty => {
                let end = document.source().len();
                self.start(document, SourceRange::new(end, end), Some(end));
                Step::default()
            }
            Message::ClickAt { at, size, editor } => {
                self.click_at(at, size, editor);
                Step::default()
            }
            Message::Action(action) => self.act(document, action),
            Message::Inline(action) => self.inline(document, page, action),
            Message::DeleteWord { backward } => self.delete_word(document, backward),
            Message::Indent { outdent } => self.indent(document, outdent),
            Message::Close => {
                self.session = None;
                self.history.seal();
                Step::default()
            }
            Message::Undo => self.restore(document, false),
            Message::Redo => self.restore(document, true),
            Message::ToggleTask { block, at } => self.toggle_task(document, block, at),
            Message::Retext(text) => self.retext(document, &text),
            Message::TogglePrivate => self.toggle_private(document, page),
            Message::PageKey { .. } | Message::MoveRows { .. } | Message::Focus => Step::default(),
        };
        if step.changed {
            page.sync(document);
            self.modified = document.source() != self.baseline;
        }
        let after = self.placement(document);
        let mut tasks = Vec::new();
        if after.is_some() && after != before {
            tasks.push(operation::focus(EDITOR_ID));
        }
        tasks.extend(step.task);
        if step.reveal
            && let (Some(placement), Some(session)) = (after, &self.session)
        {
            let (from, to) = session.line_span();
            tasks.push(page.reveal_block(placement.index(), from, to));
        }
        (Task::batch(tasks), step.changed)
    }

    fn placement(&self, document: &Document) -> Option<Placement> {
        self.session
            .as_ref()
            .map(|session| Placement::of(document, session.range))
    }

    fn start(&mut self, document: &Document, range: SourceRange, cursor: Option<usize>) {
        self.history.seal();
        self.session = Some(self.session_at(document, range, cursor, false));
    }

    fn session_at(
        &self,
        document: &Document,
        range: SourceRange,
        cursor: Option<usize>,
        source: bool,
    ) -> Session {
        Session::new(document, range, cursor, &self.context.1, source)
    }

    fn open(&mut self, document: &Document, block: BlockId, at: Point, size: Size) -> Step {
        let Some(range) = document.block(block).map(Block::range) else {
            return Step::default();
        };
        self.start(document, range, None);
        if let Some(session) = self.session.as_mut().filter(|session| !session.is_source()) {
            session.pending = Some(at);
            return Step {
                task: Some(operation::focus::<Message>(EDITOR_ID)),
                ..Step::default()
            };
        }
        let locate =
            click::locate(EDITOR_ID).map(move |editor| Message::ClickAt { at, size, editor });
        Step {
            task: Some(operation::focus::<Message>(EDITOR_ID).chain(locate)),
            ..Step::default()
        }
    }

    fn click_at(&mut self, at: Point, size: Size, editor: Rectangle) {
        let Some(Session {
            body: Body::Source(content),
            ..
        }) = &mut self.session
        else {
            return;
        };
        let fraction = if size.height > 0.0 {
            (at.y / size.height).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let inner = (editor.height - 2.0 * PADDING_Y).max(1.0);
        let point = Point::new(
            (at.x - PADDING_X).max(0.0),
            (fraction * inner).min(inner - 1.0).max(0.0),
        );
        content.perform(Action::Click(point));
    }

    fn restore(&mut self, document: &mut Document, redo: bool) -> Step {
        let change = if redo {
            self.history.redo()
        } else {
            self.history.undo()
        };
        let Some(change) = change else {
            return Step::default();
        };
        let (old, new, cursor) = if redo {
            (&change.removed, &change.inserted, change.cursor_after)
        } else {
            (&change.inserted, &change.removed, change.cursor_before)
        };
        let replaced = SourceRange::new(change.at, change.at + old.len());
        document
            .replace_range(replaced, new)
            .expect("復原記錄的範圍來自先前的修改，必在字元邊界");
        if self.is_whole() {
            self.refit(document, None, cursor);
        } else {
            let range = session::settle(document, around(document, cursor), cursor);
            self.session = Some(self.session_at(document, range, Some(cursor), false));
        }
        Step {
            changed: true,
            reveal: true,
            ..Step::default()
        }
    }
}

fn around(document: &Document, cursor: usize) -> SourceRange {
    if let Some(block) = document.block_at(cursor) {
        return block.range();
    }
    if let Some(previous) = session::previous_block(document, cursor) {
        return SourceRange::new(previous.range().start, cursor);
    }
    match session::next_block(document, cursor) {
        Some(next) => SourceRange::new(cursor, next.range().end),
        None => SourceRange::new(cursor, cursor),
    }
}
