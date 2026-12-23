use std::ops::Range;

use voile_core::document::LineEnding;
use voile_core::markup::Marker;

use super::display::{Bias, Display};
use super::markup::Markup;
use crate::editor::history::Change;
use crate::render::Context;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    Left {
        select: bool,
        word: bool,
    },
    Right {
        select: bool,
        word: bool,
    },
    Place {
        display: usize,
        bias: Bias,
        select: bool,
    },
    Vertical {
        down: bool,
        select: bool,
        target: Option<(usize, Bias)>,
    },
    Seek {
        source: usize,
        select: bool,
    },
    SelectWord {
        bias: Bias,
    },
    SelectAll,
    Insert(String),
    Paste(String),
    Backspace,
    Delete,
    DeleteWord {
        backward: bool,
    },
    Preedit(String, Option<Range<usize>>),
    Commit(String),
    Format(Marker),
    Escape,
    Indent {
        outdent: bool,
    },
    Scroll(f32),
}

impl Action {
    pub(crate) fn is_edit(&self) -> bool {
        matches!(
            self,
            Self::Insert(_)
                | Self::Paste(_)
                | Self::Backspace
                | Self::Delete
                | Self::DeleteWord { .. }
                | Self::Preedit(..)
                | Self::Commit(_)
                | Self::Format(_)
                | Self::Indent { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Leave {
    Left,
    Right,
    Up,
    Down,
    JoinBackward,
    JoinForward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    None,
    Moved,
    Edited(Change),
    Leave(Leave),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Preedit {
    pub text: String,
    pub caret: Option<Range<usize>>,
}

pub(crate) struct Inline {
    pub(super) source: String,
    pub(super) context: Context,
    pub(super) ending: LineEnding,
    pub(super) markup: Markup,
    pub(super) display: Display,
    pub(super) cursor: usize,
    pub(super) anchor: Option<usize>,
    pub(super) preedit: Option<Preedit>,
    pub(super) placed: bool,
}

impl Inline {
    pub(crate) fn new(
        source: &str,
        context: Context,
        ending: LineEnding,
        cursor: Option<usize>,
    ) -> Self {
        let mut inline = Self {
            source: source.to_owned(),
            context,
            ending,
            markup: Markup::default(),
            display: Display::default(),
            cursor: cursor.unwrap_or(0).min(source.len()),
            anchor: None,
            preedit: None,
            placed: cursor.is_some(),
        };
        inline.reparse();
        inline
    }

    #[cfg(test)]
    pub(crate) fn at(source: &str, cursor: usize) -> Self {
        Self::new(source, Context::default(), LineEnding::Lf, Some(cursor))
    }

    #[cfg(test)]
    pub(crate) fn selecting(source: &str, anchor: usize, cursor: usize) -> Self {
        let mut inline = Self::at(source, cursor);
        inline.anchor = Some(anchor);
        inline
    }

    pub(crate) fn source(&self) -> &str {
        &self.source
    }

    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    pub(crate) fn anchor(&self) -> Option<usize> {
        self.anchor
    }

    pub(crate) fn is_placed(&self) -> bool {
        self.placed
    }

    pub(crate) fn links(&self) -> &[String] {
        &self.markup.links
    }

    pub(crate) fn display(&self) -> Display {
        match &self.preedit {
            Some(preedit) => self.display.with_preedit(self.cursor, &preedit.text),
            None => self.display.clone(),
        }
    }

    pub(crate) fn caret(&self) -> usize {
        let at = self.display.display_of(self.cursor);
        match &self.preedit {
            Some(Preedit {
                caret: Some(caret), ..
            }) => at + caret.start,
            Some(preedit) => at + preedit.text.len(),
            None => at,
        }
    }

    pub(crate) fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor.filter(|&anchor| anchor != self.cursor)?;
        Some(anchor.min(self.cursor)..anchor.max(self.cursor))
    }

    pub(crate) fn selected_display(&self) -> Option<(usize, usize)> {
        let range = self.selection()?;
        Some((
            self.display.display_of(range.start),
            self.display.display_of(range.end),
        ))
    }

    pub(crate) fn selected_source(&self) -> Option<&str> {
        self.selection().map(|range| &self.source[range])
    }

    pub(crate) fn is_composing(&self) -> bool {
        self.preedit.is_some()
    }

    pub(crate) fn select(&mut self, anchor: Option<usize>, cursor: usize) {
        self.cursor = cursor.min(self.source.len());
        self.anchor = anchor.filter(|&at| at <= self.source.len());
        self.placed = true;
        self.refresh();
    }

    pub(crate) fn perform(&mut self, action: Action) -> Effect {
        self.placed = true;
        match action {
            Action::Left { select, word } => self.step(select, word, false),
            Action::Right { select, word } => self.step(select, word, true),
            Action::Place {
                display,
                bias,
                select,
            } => {
                let target = self.display.source_of(display, bias);
                self.move_to(target, select)
            }
            Action::Vertical {
                down,
                select,
                target,
            } => self.vertical(down, select, target),
            Action::Seek { source, select } => self.move_to(source.min(self.source.len()), select),
            Action::SelectWord { bias } => self.select_word(bias),
            Action::SelectAll => {
                self.anchor = Some(0);
                self.cursor = self.source.len();
                self.refresh();
                Effect::Moved
            }
            Action::Insert(text) => self.insert(&text),
            Action::Paste(text) => self.paste(&text),
            Action::Backspace => self.erase(false),
            Action::Delete => self.erase(true),
            Action::DeleteWord { backward } => self.delete_word(backward),
            Action::Preedit(text, caret) => {
                self.preedit = (!text.is_empty()).then_some(Preedit { text, caret });
                Effect::None
            }
            Action::Commit(text) => {
                self.preedit = None;
                self.paste(&text)
            }
            Action::Format(marker) => self.format(marker),
            Action::Escape | Action::Indent { .. } | Action::Scroll(_) => Effect::None,
        }
    }

    pub(super) fn reparse(&mut self) {
        self.markup = Markup::parse(&self.source, &self.context);
        self.refresh();
    }

    pub(super) fn refresh(&mut self) {
        let cursor = self.placed.then_some(self.cursor);
        self.display = Display::build(&self.source, &self.markup, cursor);
    }
}
