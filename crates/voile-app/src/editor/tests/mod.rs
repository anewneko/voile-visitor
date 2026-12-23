mod editing;
mod indent;
mod inline;
mod keys;
mod layout;
mod perf;
mod private;
mod undo;
mod whole;

use iced::widget::text_editor::{Action, Edit, Motion, Position};
use iced::{Point, Size};
use voile_core::document::{Block, BlockKind, Document, SourceRange};

use super::{Message, State};
use crate::render::Page;

pub(super) struct Fixture {
    pub(super) document: Document,
    pub(super) page: Page,
    pub(super) state: State,
    pub(super) original: String,
}

impl Fixture {
    pub(super) fn new(source: &str) -> Self {
        let document = Document::new(source);
        let page = Page::new(&document, &crate::theme::theme(false));
        let state = State::new(&document);
        Self {
            document,
            page,
            state,
            original: source.to_owned(),
        }
    }

    pub(super) fn send(&mut self, message: Message) -> bool {
        let (_task, changed) = self
            .state
            .update(&mut self.document, &mut self.page, message);
        assert_eq!(self.page.len(), self.document.blocks().len());
        changed
    }

    pub(super) fn open(&mut self, starting: &str) {
        let block = self
            .document
            .blocks()
            .iter()
            .find(|block| self.document.source()[block.range().start..].starts_with(starting))
            .unwrap_or_else(|| panic!("找不到以 {starting:?} 開頭的區塊"))
            .id();
        self.send(Message::Open {
            block,
            at: Point::ORIGIN,
            size: Size::new(100.0, 20.0),
        });
    }

    pub(super) fn act(&mut self, action: Action) -> bool {
        self.send(Message::Action(action))
    }

    pub(super) fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let edit = if c == '\n' {
                Edit::Enter
            } else {
                Edit::Insert(c)
            };
            self.act(Action::Edit(edit));
        }
    }

    pub(super) fn key(&mut self, edit: Edit) -> bool {
        self.act(Action::Edit(edit))
    }

    pub(super) fn go(&mut self, motion: Motion) {
        self.act(Action::Move(motion));
    }

    pub(super) fn source(&self) -> &str {
        self.document.source()
    }

    pub(super) fn range(&self) -> SourceRange {
        self.state.editing().expect("正在編輯").0
    }

    pub(super) fn editing(&self) -> &str {
        &self.document.source()[self.range().to_range()]
    }

    pub(super) fn cursor(&self) -> Position {
        self.state.editing().expect("正在編輯").2.position
    }

    pub(super) fn editor_text(&self) -> String {
        self.state.editing().expect("正在編輯").1
    }

    pub(super) fn kinds(&self) -> Vec<BlockKind> {
        self.document.blocks().iter().map(Block::kind).collect()
    }

    pub(super) fn assert_untouched_outside(&self, start: usize, end_from_back: usize) {
        let source = self.source();
        assert_eq!(
            &source[..start],
            &self.original[..start],
            "編輯處之前的位元組應不變"
        );
        assert_eq!(
            &source[source.len() - end_from_back..],
            &self.original[self.original.len() - end_from_back..],
            "編輯處之後的位元組應不變"
        );
        assert_eq!(
            self.editor_text(),
            self.editing(),
            "編輯框文字應等於原文範圍"
        );
    }
}

pub(super) fn at(line: usize, column: usize) -> Position {
    Position { line, column }
}
