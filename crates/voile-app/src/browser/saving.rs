use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use voile_core::document::Document;
use voile_core::draft::{self, ContentHash, SaveError};
use voile_core::privacy::count_exposed;
use voile_core::watch::Observation;

use super::drafting::{After, Stored};
use super::loading::Arrival;
use super::tab::{Content, Loaded, Tab, TabId};
use super::{Browser, Message};
use crate::conflict::{Choice, Prompt};
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::saving as words;

pub(crate) struct Saving {
    ticket: u64,
    text: Arc<str>,
    closing: bool,
    again: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SaveOutcome {
    Done(ContentHash),
    Conflict,
    Missing,
    Failed(Phrase),
}

impl From<Result<ContentHash, SaveError>> for SaveOutcome {
    fn from(result: Result<ContentHash, SaveError>) -> Self {
        match result {
            Ok(hash) => Self::Done(hash),
            Err(SaveError::Conflict { .. }) => Self::Conflict,
            Err(SaveError::Missing { .. }) => Self::Missing,
            Err(error) => Self::Failed(error.into()),
        }
    }
}

impl Loaded {
    pub(super) fn holds_newer_edits(&self) -> bool {
        match &self.saving {
            Some(saving) => *saving.text != *self.document.source(),
            None => self.editor.is_modified(),
        }
    }

    pub(super) fn is_unsaved(&self) -> bool {
        self.editor.is_modified() || self.saving.is_some()
    }
}

impl Tab {
    pub(super) fn is_saving(&self) -> bool {
        self.content
            .loaded()
            .is_some_and(|loaded| loaded.saving.is_some())
    }
}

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
            if !loaded.holds_newer_edits() {
                return self.settle(vec![id], After::RequestClose(id));
            }
            loaded.prompt = Some(Prompt::Close);
        }
        self.activate(id)
    }

    pub(super) fn save(&mut self, id: TabId, closing: bool) -> Task<Message> {
        let Some((_, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        if loaded
            .prompt
            .as_ref()
            .is_some_and(|prompt| *prompt != Prompt::Close)
        {
            return Task::none();
        }
        let newer = loaded.holds_newer_edits();
        if let Some(saving) = loaded.saving.as_mut() {
            saving.closing |= closing;
            saving.again |= newer;
            loaded.prompt = None;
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
        self.start_save(id, closing, false)
    }

    fn start_save(&mut self, id: TabId, closing: bool, overwrite: bool) -> Task<Message> {
        let ticket = self.new_serial();
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        let text: Arc<str> = loaded.document.source().into();
        let base = loaded.base;
        loaded.prompt = None;
        loaded.touched = ticket;
        loaded.saving = Some(Saving {
            ticket,
            text: Arc::clone(&text),
            closing,
            again: false,
        });
        let target = path.clone();
        self.disk.write(
            &path,
            move || {
                SaveOutcome::from(if overwrite {
                    draft::save_anyway(&target, &text)
                } else {
                    draft::save(&target, &text, base)
                })
            },
            move |outcome| {
                let failed = || SaveOutcome::Failed(Common::NoBackground.into());
                Message::Stored(Stored::Saved(id, ticket, outcome.unwrap_or_else(failed)))
            },
        )
    }

    pub(super) fn after_save(
        &mut self,
        id: TabId,
        ticket: u64,
        outcome: SaveOutcome,
    ) -> Task<Message> {
        let Some((_, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        let Some(saving) = loaded.saving.take_if(|saving| saving.ticket == ticket) else {
            return Task::none();
        };
        let closing = saving.closing;
        let prompt = match outcome {
            SaveOutcome::Done(hash) => return self.saved(id, &saving, hash),
            SaveOutcome::Conflict => Some(Prompt::SaveConflict { closing }),
            SaveOutcome::Missing => Some(Prompt::SaveMissing { closing }),
            SaveOutcome::Failed(error) => {
                self.status = Some(words::Save::Failed { error }.into());
                None
            }
        };
        if let Some((_, loaded)) = self.loaded_tab_mut(id) {
            loaded.saved_notice = None;
            loaded.prompt = prompt.or_else(|| loaded.prompt.take());
        }
        self.save_failed(id);
        self.recheck(id)
    }

    fn saved(&mut self, id: TabId, saving: &Saving, hash: ContentHash) -> Task<Message> {
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        loaded.base = hash;
        loaded.editor.mark_saved(&saving.text, &loaded.document);
        let modified = loaded.editor.is_modified();
        let exposed = if modified {
            count_exposed(&Document::new(&*saving.text))
        } else {
            count_exposed(&loaded.document)
        };
        loaded.draft_dirty = modified;
        if !modified && loaded.prompt == Some(Prompt::Close) {
            loaded.prompt = None;
        }
        let again = modified && saving.again;
        if modified && saving.closing && !again {
            loaded.prompt = Some(Prompt::Close);
        }
        let notice = loaded.saved_notice.take_if(|_| !again);
        self.status = Some(notice.unwrap_or_else(|| {
            let path = path.display().to_string();
            match exposed {
                0 => words::Save::Done { path }.into(),
                count => words::Save::DoneExposed { count, path }.into(),
            }
        }));
        if modified {
            self.persist(id);
        } else {
            self.forget_draft(&path, id, Some(exposed));
        }
        if saving.closing && !modified {
            return self.close(id);
        }
        let next = if again {
            self.save(id, saving.closing)
        } else {
            Task::none()
        };
        let written = Observation::saved(&saving.text, hash);
        let twin = self.update_twin(id, written);
        let checked = self.recheck(id);
        Task::batch([next, twin, checked])
    }

    pub(super) fn choose(&mut self, id: TabId, choice: Choice) -> Task<Message> {
        let Some((_, loaded)) = self.loaded_tab_mut(id) else {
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
                self.settle(vec![id], After::Close(id))
            }
            (Prompt::Close, Choice::Discard) => self.settle(vec![id], After::Discard(id, true)),
            (
                Prompt::SaveConflict { closing } | Prompt::SaveMissing { closing },
                Choice::KeepMine | Choice::Recreate,
            ) => self.start_save(id, closing, true),
            (Prompt::SaveConflict { closing }, Choice::TakeFile) => {
                self.settle(vec![id], After::Discard(id, closing))
            }
            (Prompt::DraftConflict { draft }, Choice::UseDraft) => {
                loaded.base = ContentHash::of(loaded.document.source());
                loaded.replace_text(draft);
                loaded.draft_dirty = true;
                self.persist(id);
                Task::none()
            }
            (Prompt::DraftConflict { .. }, Choice::TakeFile) => {
                let path = self
                    .tab(id)
                    .map_or_else(PathBuf::new, |tab| tab.path().to_path_buf());
                self.forget_draft(&path, id, None);
                Task::none()
            }
            (Prompt::Move(plan), Choice::Move) => self.confirm_move(*plan),
            (prompt, _) => {
                loaded.prompt = Some(prompt);
                Task::none()
            }
        }
    }

    pub(super) fn discard(&mut self, id: TabId, closing: bool) -> Task<Message> {
        let Some((path, _)) = self.loaded_tab_mut(id) else {
            return Task::none();
        };
        self.forget_draft(&path, id, None);
        if closing {
            return self.close(id);
        }
        let Some(tab) = self.tab_mut(id) else {
            return Task::none();
        };
        tab.content = Content::Waiting;
        let history = tab.history.clone();
        self.load(id, history, Arrival::Plain)
    }

    fn exit(&mut self) -> Task<Message> {
        self.exiting = true;
        self.persist_all();
        self.try_exit()
    }

    pub(super) fn try_exit(&mut self) -> Task<Message> {
        if !self.exiting || self.is_storing() {
            return Task::none();
        }
        let dirty = |tab: &Tab| tab.content.loaded().is_some_and(|one| one.draft_dirty);
        if !self.exit_blocked && self.tabs.iter().any(dirty) {
            self.persist_all();
            return Task::none();
        }
        iced::exit()
    }

    pub(super) fn is_storing(&self) -> bool {
        let busy = |tab: &Tab| {
            tab.content
                .loaded()
                .is_some_and(|loaded| loaded.saving.is_some() || loaded.draft_writing.is_some())
        };
        self.disk.is_writing()
            || self.tabs.iter().any(busy)
            || self.session.is_writing()
            || self.bookmarks.is_writing()
    }

    pub(super) fn loaded_tab_mut(&mut self, id: TabId) -> Option<(PathBuf, &mut Loaded)> {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id)?;
        let path = tab.path().to_path_buf();
        Some((path, tab.content.loaded_mut()?))
    }
}
