use iced::Task;
use voile_core::diff::Diff;

use super::tab::{Loaded, TabId};
use super::watching::refresh;
use super::{Browser, Message};
use crate::conflict::{Choice, Compare, Prompt};
use crate::editor;
use crate::i18n::conflict::Notice;

impl Browser {
    pub(super) fn compare(&mut self, id: TabId, back: Prompt) -> Task<Message> {
        let Some((path, loaded)) = self.comparing_tab(id) else {
            return Task::none();
        };
        let mine = match &back {
            Prompt::DraftConflict { draft } => draft.clone(),
            _ => loaded.document.source().to_owned(),
        };
        match Diff::against_file(mine, &path) {
            Ok(diff) => loaded.prompt = Some(Prompt::Compare(Box::new(Compare::new(diff, back)))),
            Err(error) => {
                loaded.prompt = Some(back);
                self.status = Some(
                    Notice::CannotCompare {
                        error: error.into(),
                    }
                    .into(),
                );
            }
        }
        Task::none()
    }

    pub(super) fn comparing(
        &mut self,
        id: TabId,
        mut compare: Compare,
        choice: Choice,
    ) -> Task<Message> {
        let Some((_, loaded)) = self.comparing_tab(id) else {
            return Task::none();
        };
        match choice {
            Choice::Pick(hunk, side) => compare.merge.choose(hunk, side),
            Choice::PickAll(side) => compare.merge.choose_all(side),
            Choice::Cancel => {
                loaded.prompt = Some(compare.back);
                return Task::none();
            }
            Choice::Apply => {
                if let Some(merged) = compare.merge.result() {
                    return self.apply_merge(id, compare.merge.diff().theirs().to_owned(), merged);
                }
            }
            _ => {}
        }
        loaded.prompt = Some(Prompt::Compare(Box::new(compare)));
        Task::none()
    }

    fn apply_merge(&mut self, id: TabId, theirs: String, merged: String) -> Task<Message> {
        let Some((path, loaded)) = self.comparing_tab(id) else {
            return Task::none();
        };
        refresh(loaded, theirs);
        let (task, _) = loaded.editor.update(
            &mut loaded.document,
            &mut loaded.page,
            editor::Message::Retext(merged),
        );
        loaded.draft_dirty = true;
        let modified = loaded.editor.is_modified();
        let persisted = self.persist(id);
        self.status = Some(match (modified, persisted) {
            (_, Err(error)) => Notice::MergedWithoutDraft { error }.into(),
            (true, Ok(())) => Notice::Merged {
                path: path.display().to_string(),
            }
            .into(),
            (false, Ok(())) => Notice::MergedSame {
                path: path.display().to_string(),
            }
            .into(),
        });
        task.map(Message::Editor)
    }

    fn comparing_tab(&mut self, id: TabId) -> Option<(std::path::PathBuf, &mut Loaded)> {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id)?;
        let path = tab.path().to_path_buf();
        Some((path, tab.content.loaded_mut()?))
    }
}
