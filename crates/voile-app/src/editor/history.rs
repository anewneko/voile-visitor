use std::collections::VecDeque;

const LIMIT: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Typing,
    Deleting,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    pub cursor_before: usize,
    pub cursor_after: usize,
    pub kind: Kind,
}

impl Change {
    fn absorb(&mut self, next: &Change) -> bool {
        match (self.kind, next.kind) {
            (Kind::Typing, Kind::Typing)
                if self.removed.is_empty()
                    && next.removed.is_empty()
                    && next.at == self.at + self.inserted.len() =>
            {
                self.inserted.push_str(&next.inserted);
            }
            (Kind::Deleting, Kind::Deleting)
                if self.inserted.is_empty() && next.inserted.is_empty() =>
            {
                if next.at + next.removed.len() == self.at {
                    self.removed.insert_str(0, &next.removed);
                    self.at = next.at;
                } else if next.at == self.at {
                    self.removed.push_str(&next.removed);
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        self.cursor_after = next.cursor_after;
        true
    }
}

#[derive(Debug, Default)]
pub(crate) struct History {
    undo: VecDeque<Change>,
    redo: Vec<Change>,
    sealed: bool,
}

impl History {
    pub(crate) fn record(&mut self, change: Change) {
        self.redo.clear();
        let merged = !self.sealed
            && self
                .undo
                .back_mut()
                .is_some_and(|last| last.absorb(&change));
        self.sealed = change.kind == Kind::Other;
        if !merged {
            self.undo.push_back(change);
            if self.undo.len() > LIMIT {
                self.undo.pop_front();
            }
        }
    }

    pub(crate) fn seal(&mut self) {
        self.sealed = true;
    }

    pub(crate) fn undo(&mut self) -> Option<Change> {
        let change = self.undo.pop_back()?;
        self.redo.push(change.clone());
        self.sealed = true;
        Some(change)
    }

    pub(crate) fn redo(&mut self) -> Option<Change> {
        let change = self.redo.pop()?;
        self.undo.push_back(change.clone());
        self.sealed = true;
        Some(change)
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.undo.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(at: usize, removed: &str, inserted: &str, kind: Kind) -> Change {
        Change {
            at,
            removed: removed.to_owned(),
            inserted: inserted.to_owned(),
            cursor_before: at + removed.len(),
            cursor_after: at + inserted.len(),
            kind,
        }
    }

    #[test]
    fn consecutive_typing_merges_until_sealed() {
        let mut history = History::default();
        history.record(change(0, "", "a", Kind::Typing));
        history.record(change(1, "", "b", Kind::Typing));
        assert_eq!(history.len(), 1);
        history.seal();
        history.record(change(2, "", "c", Kind::Typing));
        assert_eq!(history.len(), 2);
        let last = history.undo().unwrap();
        assert_eq!(last.inserted, "c");
        let first = history.undo().unwrap();
        assert_eq!((first.inserted.as_str(), first.cursor_after), ("ab", 2));
    }

    #[test]
    fn enter_breaks_typing_into_separate_steps() {
        let mut history = History::default();
        history.record(change(0, "", "a", Kind::Typing));
        history.record(change(1, "", "\n", Kind::Other));
        history.record(change(2, "", "b", Kind::Typing));
        assert_eq!(history.len(), 3);
    }

    #[test]
    fn typing_elsewhere_starts_a_new_step() {
        let mut history = History::default();
        history.record(change(0, "", "a", Kind::Typing));
        history.record(change(5, "", "b", Kind::Typing));
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn backspaces_and_deletes_merge_in_their_direction() {
        let mut history = History::default();
        history.record(change(4, "d", "", Kind::Deleting));
        history.record(change(3, "c", "", Kind::Deleting));
        assert_eq!(history.len(), 1);
        let merged = history.undo().unwrap();
        assert_eq!((merged.at, merged.removed.as_str()), (3, "cd"));

        history.record(change(1, "x", "", Kind::Deleting));
        history.record(change(1, "y", "", Kind::Deleting));
        let merged = history.undo().unwrap();
        assert_eq!((merged.at, merged.removed.as_str()), (1, "xy"));
    }

    #[test]
    fn redo_replays_and_new_changes_clear_it() {
        let mut history = History::default();
        history.record(change(0, "", "a", Kind::Typing));
        let undone = history.undo().unwrap();
        assert_eq!(history.redo(), Some(undone));
        assert!(history.redo().is_none());
        history.undo();
        history.record(change(0, "", "z", Kind::Typing));
        assert!(history.redo().is_none());
    }

    #[test]
    fn history_keeps_at_most_the_limit() {
        let mut history = History::default();
        for index in 0..LIMIT + 5 {
            history.record(change(index, "", "a", Kind::Other));
        }
        assert_eq!(history.len(), LIMIT);
    }
}
