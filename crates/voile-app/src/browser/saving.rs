use std::path::Path;
use std::time::Instant;

use iced::Task;
use voile_core::draft::{self, ContentHash, Draft, DraftError, Recovery, SaveError};
use voile_core::privacy::count_exposed;
use voile_core::watch::same_path;

use super::tab::{Content, Loaded, TabId};
use super::timer::after;
use super::{Browser, Message};
use crate::conflict::{Choice, Prompt};
use crate::i18n::Phrase;
use crate::i18n::saving as words;

impl Browser {
    pub(super) fn saving(&mut self, message: &Message) -> Task<Message> {
        match message {
            Message::Save => self
                .active
                .map_or_else(Task::none, |id| self.save(id, false)),
            &Message::Prompt(id, choice) => self.choose(id, choice),
            Message::Escape => self.escape(),
            &Message::EscapeFrom { editor } => self.escape_from(editor),
            Message::DraftDue => self.draft_due(),
            Message::CloseRequested => self.exit(),
            _ => Task::none(),
        }
    }

    pub(super) fn request_close(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return Task::none();
        };
        if !tab.is_modified() {
            return self.close(id);
        }
        if let Some(loaded) = tab.content.loaded_mut() {
            loaded.prompt = Some(Prompt::Close);
        }
        self.activate(id)
    }

    pub(super) fn schedule_draft(&mut self) -> Task<Message> {
        if self.drafts.is_none() {
            return Task::none();
        }
        let pending = self.draft_pending.replace(Instant::now()).is_some();
        if pending {
            Task::none()
        } else {
            after(self.draft_delay, Message::DraftDue)
        }
    }

    pub(super) fn persist(&mut self, id: TabId) -> Result<(), Phrase> {
        let store = self.drafts.clone();
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return Ok(());
        };
        if !loaded.draft_dirty {
            return Ok(());
        }
        let Some(store) = store else {
            return Err(words::Draft::NoFolder.into());
        };
        loaded.draft_dirty = false;
        let result = if loaded.editor.is_modified() {
            store.save(&Draft::new(
                path.clone(),
                loaded.base,
                loaded.document.source().to_owned(),
            ))
        } else {
            self.remove_draft(&path, id)
        };
        result.map_err(|error| {
            self.mark_dirty(id);
            let error = Phrase::from(error);
            self.status = Some(error.clone());
            error
        })
    }

    pub(super) fn recover(&mut self, id: TabId) {
        let Some(store) = self.drafts.clone() else {
            return;
        };
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id)
            && let Content::Missing { draft } = &mut tab.content
        {
            *draft = matches!(
                store.load(tab.history.current().path.as_path()),
                Ok(Some(_))
            );
            return;
        }
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return;
        };
        let draft = match store.load(&path) {
            Ok(Some(draft)) => draft,
            Ok(None) => return,
            Err(error) => {
                self.status = Some(error.into());
                return;
            }
        };
        match draft.recovery(loaded.document.source()) {
            Recovery::Restore => {
                loaded.replace_text(draft.text);
                self.status = Some(
                    words::Draft::Restored {
                        path: path.display().to_string(),
                    }
                    .into(),
                );
            }
            Recovery::Conflict => loaded.prompt = Some(Prompt::DraftConflict { draft: draft.text }),
            Recovery::Obsolete => {
                if let Err(error) = self.remove_draft(&path, id) {
                    self.status = Some(error.into());
                }
            }
        }
    }

    pub(super) fn refresh_waiting_drafts(&mut self) {
        self.waiting_drafts = self
            .drafts
            .as_ref()
            .and_then(|store| store.list().ok())
            .unwrap_or_default()
            .into_iter()
            .map(|draft| draft.path)
            .filter(|path| !self.tabs.iter().any(|tab| same_path(tab.path(), path)))
            .collect();
    }

    pub(super) fn save(&mut self, id: TabId, closing: bool) -> Task<Message> {
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        if loaded
            .prompt
            .as_ref()
            .is_some_and(|prompt| *prompt != Prompt::Close)
        {
            return Task::none();
        }
        if !loaded.editor.is_modified() {
            loaded.prompt = None;
            return if closing {
                self.close(id)
            } else {
                Task::none()
            };
        }
        let result = draft::save(&path, loaded.document.source(), loaded.base);
        self.after_save(id, result, closing)
    }

    fn after_save(
        &mut self,
        id: TabId,
        result: Result<ContentHash, SaveError>,
        closing: bool,
    ) -> Task<Message> {
        let prompt = match result {
            Ok(hash) => {
                self.saved(id, hash);
                return if closing {
                    self.close(id)
                } else {
                    self.update_twin(id)
                };
            }
            Err(SaveError::Conflict { .. }) => Some(Prompt::SaveConflict { closing }),
            Err(SaveError::Missing { .. }) => Some(Prompt::SaveMissing { closing }),
            Err(error) => {
                self.status = Some(
                    words::Save::Failed {
                        error: error.into(),
                    }
                    .into(),
                );
                None
            }
        };
        if let Some((_, loaded)) = self.loaded_tab_mut(id) {
            loaded.prompt = prompt;
        }
        Task::none()
    }

    fn saved(&mut self, id: TabId, hash: ContentHash) {
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return;
        };
        loaded.base = hash;
        loaded.editor.mark_saved(&loaded.document);
        loaded.draft_dirty = false;
        loaded.prompt = None;
        let exposed = count_exposed(&loaded.document);
        let removed = self.remove_draft(&path, id).map_err(Phrase::from);
        let path = path.display().to_string();
        let saved = match (exposed, removed) {
            (0, Ok(())) => words::Save::Done { path },
            (0, Err(error)) => words::Save::DraftLeft { error },
            (count, Ok(())) => words::Save::DoneExposed { count, path },
            (count, Err(error)) => words::Save::DraftLeftExposed { count, error },
        };
        self.status = Some(saved.into());
    }

    pub(super) fn choose(&mut self, id: TabId, choice: Choice) -> Task<Message> {
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        let Some(prompt) = loaded.prompt.take() else {
            return Task::none();
        };
        match (prompt, choice) {
            (Prompt::Compare(compare), choice) => self.comparing(id, *compare, choice),
            (
                prompt @ (Prompt::SaveConflict { .. } | Prompt::DraftConflict { .. }),
                Choice::Compare,
            ) => self.compare(id, prompt),
            (prompt, Choice::Cancel) if prompt.cancellable() => Task::none(),
            (Prompt::Close, Choice::Save) => self.save(id, true),
            (Prompt::Close, Choice::KeepDraft) => {
                loaded.draft_dirty = true;
                match self.persist(id) {
                    Ok(()) => self.close(id),
                    Err(error) => {
                        self.status = Some(words::Draft::NotClosed { error }.into());
                        Task::none()
                    }
                }
            }
            (Prompt::Close, Choice::Discard) => self.discard(&path, id, true),
            (
                Prompt::SaveConflict { closing } | Prompt::SaveMissing { closing },
                Choice::KeepMine | Choice::Recreate,
            ) => {
                let result = draft::save_anyway(&path, loaded.document.source());
                self.after_save(id, result, closing)
            }
            (Prompt::SaveConflict { closing }, Choice::TakeFile) => {
                self.discard(&path, id, closing)
            }
            (Prompt::DraftConflict { draft }, Choice::UseDraft) => {
                loaded.base = ContentHash::of(loaded.document.source());
                loaded.replace_text(draft);
                loaded.draft_dirty = true;
                let _ = self.persist(id);
                Task::none()
            }
            (Prompt::DraftConflict { .. }, Choice::TakeFile) => {
                if let Err(error) = self.remove_draft(&path, id) {
                    self.status = Some(error.into());
                }
                Task::none()
            }
            (Prompt::Move(plan), Choice::Move) => self.confirm_move(*plan),
            (prompt, _) => {
                loaded.prompt = Some(prompt);
                Task::none()
            }
        }
    }

    fn discard(&mut self, path: &Path, id: TabId, closing: bool) -> Task<Message> {
        if let Err(error) = self.remove_draft(path, id) {
            self.status = Some(error.into());
        }
        if closing {
            return self.close(id);
        }
        let theme = self.theme();
        let serial = self.new_serial();
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.reload(&theme, serial);
        }
        self.refresh_shown(id)
    }

    fn draft_due(&mut self) -> Task<Message> {
        let Some(at) = self.draft_pending else {
            return Task::none();
        };
        let elapsed = at.elapsed();
        if elapsed < self.draft_delay {
            return after(self.draft_delay.saturating_sub(elapsed), Message::DraftDue);
        }
        self.draft_pending = None;
        let _ = self.flush_drafts();
        Task::none()
    }

    fn exit(&mut self) -> Task<Message> {
        if self.flush_drafts() || self.exit_blocked {
            return iced::exit();
        }
        self.exit_blocked = true;
        let problem = self
            .status
            .take()
            .unwrap_or_else(|| words::Draft::CannotWrite.into());
        self.status = Some(words::Draft::ExitBlocked { problem }.into());
        Task::none()
    }

    fn flush_drafts(&mut self) -> bool {
        let ids: Vec<TabId> = self.tabs.iter().map(|tab| tab.id).collect();
        let mut all = true;
        for id in ids {
            all &= self.persist(id).is_ok();
        }
        all
    }

    fn remove_draft(&mut self, path: &Path, except: TabId) -> Result<(), DraftError> {
        if let Some(store) = &self.drafts {
            store.remove(path)?;
        }
        let others: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|tab| tab.id != except && tab.path() == path && tab.is_modified())
            .map(|tab| tab.id)
            .collect();
        for other in others {
            self.mark_dirty(other);
            let _ = self.persist(other);
        }
        Ok(())
    }

    pub(super) fn mark_dirty(&mut self, id: TabId) {
        if let Some((_, loaded)) = self.loaded_tab_mut(id) {
            loaded.draft_dirty = true;
        }
    }

    fn loaded_tab_mut(&mut self, id: TabId) -> Option<(std::path::PathBuf, &mut Loaded)> {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id)?;
        let path = tab.path().to_path_buf();
        Some((path, tab.content.loaded_mut()?))
    }
}
