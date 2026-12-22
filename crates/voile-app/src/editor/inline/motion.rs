use super::display::{Bias, Display};
use super::edit;
use super::state::{Effect, Inline, Leave};
use crate::render::word_around;

impl Inline {
    pub(super) fn step(&mut self, select: bool, word: bool, forward: bool) -> Effect {
        if let (false, Some(range)) = (select, self.selection()) {
            let target = if forward { range.end } else { range.start };
            return self.move_to(target, false);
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
        let stuck = source == self.cursor && self.selection().is_none();
        if stuck && !select && !word {
            return Effect::Leave(if forward { Leave::Right } else { Leave::Left });
        }
        self.move_to(source, select)
    }

    pub(super) fn vertical(
        &mut self,
        down: bool,
        select: bool,
        target: Option<(usize, Bias)>,
    ) -> Effect {
        match target {
            Some((display, bias)) => {
                let source = self.display.source_of(display, bias);
                self.move_to(source, select)
            }
            None if select => {
                let edge = if down { self.source.len() } else { 0 };
                self.move_to(edge, true)
            }
            None => Effect::Leave(if down { Leave::Down } else { Leave::Up }),
        }
    }

    pub(super) fn select_word(&mut self, bias: Bias) -> Effect {
        let hidden = Display::build(&self.source, &self.markup, None);
        let at = hidden.display_of(self.cursor);
        let word = word_around(&hidden.text, at, bias == Bias::Before);
        if word.is_empty() {
            return self.move_to(self.cursor, false);
        }
        let start = hidden.source_of(word.start, Bias::After);
        let end = hidden.source_of(word.end, Bias::Before);
        self.anchor = Some(start);
        self.cursor = end.max(start);
        self.refresh();
        Effect::Moved
    }

    pub(super) fn move_to(&mut self, target: usize, select: bool) -> Effect {
        if select {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = target;
        self.refresh();
        Effect::Moved
    }

    pub(super) fn word_target(&self, forward: bool) -> usize {
        let text = &self.display.text;
        let at = self.display.display_of(self.cursor);
        if forward {
            self.display
                .source_of(edit::word_right(text, at), Bias::Before)
        } else {
            self.display
                .source_of(edit::word_left(text, at), Bias::After)
        }
    }
}

pub(super) fn opposite(bias: Bias) -> Bias {
    match bias {
        Bias::Before => Bias::After,
        Bias::After => Bias::Before,
    }
}

pub(super) fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
}

pub(super) fn previous_char(text: &str, at: usize) -> usize {
    text[..at]
        .chars()
        .next_back()
        .map_or(at, |c| at - c.len_utf8())
}
