use std::ops::Range;

use super::display::{Bias, Display};
use super::edit::{self, Replacement};
use super::markup::Markup;
use crate::editor::history::{Change, History, Kind};

#[derive(Debug, Clone, PartialEq, Eq)]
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
    SelectAll,
    Insert(String),
    Paste(String),
    Backspace,
    Delete,
    Preedit(String, Option<Range<usize>>),
    Commit(String),
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Preedit {
    pub text: String,
    pub caret: Option<Range<usize>>,
}

pub(crate) struct Inline {
    source: String,
    markup: Markup,
    display: Display,
    cursor: usize,
    anchor: Option<usize>,
    preedit: Option<Preedit>,
    history: History,
}

impl Inline {
    pub(crate) fn new(source: &str) -> Self {
        let mut inline = Self {
            source: source.to_owned(),
            markup: Markup::default(),
            display: Display::default(),
            cursor: 0,
            anchor: None,
            preedit: None,
            history: History::default(),
        };
        inline.reparse();
        inline
    }

    #[cfg(test)]
    pub(crate) fn at(source: &str, cursor: usize) -> Self {
        let mut inline = Self::new(source);
        inline.cursor = cursor;
        inline.refresh();
        inline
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

    pub(crate) fn perform(&mut self, action: Action) {
        match action {
            Action::Left { select, word } => self.step(select, word, false),
            Action::Right { select, word } => self.step(select, word, true),
            Action::Place {
                display,
                bias,
                select,
            } => {
                let target = self.display.source_of(display, bias);
                self.move_to(target, select);
            }
            Action::SelectAll => {
                self.anchor = Some(0);
                self.cursor = self.source.len();
                self.refresh();
            }
            Action::Insert(text) => {
                let kind = if self.selection().is_some() {
                    Kind::Other
                } else {
                    Kind::Typing
                };
                self.type_text(&text, kind);
            }
            Action::Paste(text) => self.type_text(&text.replace("\r\n", "\n"), Kind::Other),
            Action::Backspace => self.erase(false),
            Action::Delete => self.erase(true),
            Action::Preedit(text, caret) => {
                self.preedit = (!text.is_empty()).then_some(Preedit { text, caret });
            }
            Action::Commit(text) => {
                self.preedit = None;
                self.history.seal();
                self.type_text(&text, Kind::Other);
            }
            Action::Undo => {
                if let Some(change) = self.history.undo() {
                    self.apply(change.at, change.inserted.len(), &change.removed);
                    self.cursor = change.cursor_before;
                    self.anchor = None;
                    self.reparse();
                }
            }
            Action::Redo => {
                if let Some(change) = self.history.redo() {
                    self.apply(change.at, change.removed.len(), &change.inserted);
                    self.cursor = change.cursor_after;
                    self.anchor = None;
                    self.reparse();
                }
            }
        }
    }

    fn step(&mut self, select: bool, word: bool, forward: bool) {
        if let (false, Some(range)) = (select, self.selection()) {
            let target = if forward { range.end } else { range.start };
            self.move_to(target, false);
            return;
        }
        let text = &self.display.text;
        let at = self.display.display_of(self.cursor);
        let (target, bias) = match (forward, word) {
            (true, true) => (edit::word_right(text, at), Bias::Before),
            (true, false) => (next_char(text, at), Bias::Before),
            (false, true) => (edit::word_left(text, at), Bias::After),
            (false, false) => (previous_char(text, at), Bias::After),
        };
        let mut source = self.display.source_of(target, bias);
        if source == self.cursor && target != at {
            source = self.display.source_of(target, opposite(bias));
        }
        self.move_to(source, select);
    }

    fn move_to(&mut self, target: usize, select: bool) {
        if select {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = target;
        self.history.seal();
        self.refresh();
    }

    fn type_text(&mut self, text: &str, kind: Kind) {
        let deletions = match self.selection() {
            Some(range) => edit::deletions(&self.source, &self.markup, &self.display, range),
            None => Vec::new(),
        };
        let replacement = edit::replacement(&self.source, &deletions, self.cursor, text);
        self.commit(replacement, kind);
    }

    fn erase(&mut self, forward: bool) {
        let range = if let Some(range) = self.selection() {
            range
        } else {
            let text = &self.display.text;
            let at = self.display.display_of(self.cursor);
            let other = if forward {
                next_char(text, at)
            } else {
                previous_char(text, at)
            };
            if other == at {
                return;
            }
            match self.display.char_source(at.min(other)..at.max(other)) {
                Some(range) => range,
                None => return,
            }
        };
        let kind = if self.selection().is_some() {
            Kind::Other
        } else {
            Kind::Deleting
        };
        let deletions = edit::deletions(&self.source, &self.markup, &self.display, range.clone());
        let replacement = edit::replacement(&self.source, &deletions, range.start, "");
        self.commit(replacement, kind);
    }

    fn commit(&mut self, replacement: Replacement, kind: Kind) {
        if replacement.removed == replacement.inserted {
            return;
        }
        let Replacement {
            at,
            removed,
            inserted,
            cursor,
        } = replacement;
        self.history.record(Change {
            at,
            removed: removed.clone(),
            inserted: inserted.clone(),
            cursor_before: self.cursor,
            cursor_after: cursor,
            kind,
        });
        self.apply(at, removed.len(), &inserted);
        self.cursor = cursor;
        self.anchor = None;
        self.reparse();
    }

    fn apply(&mut self, at: usize, len: usize, text: &str) {
        self.source.replace_range(at..at + len, text);
    }

    fn reparse(&mut self) {
        self.markup = Markup::parse(&self.source);
        self.refresh();
    }

    fn refresh(&mut self) {
        self.display = Display::build(&self.source, &self.markup, self.cursor);
    }
}

fn opposite(bias: Bias) -> Bias {
    match bias {
        Bias::Before => Bias::After,
        Bias::After => Bias::Before,
    }
}

fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
}

fn previous_char(text: &str, at: usize) -> usize {
    text[..at]
        .chars()
        .next_back()
        .map_or(at, |c| at - c.len_utf8())
}
