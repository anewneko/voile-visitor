use std::path::{Path, PathBuf};
use std::time::Instant;

use iced::Task;
use voile_core::draft::Draft;
use voile_core::watch::same_path;

use super::bookmarks::Pane;
use super::saving::SaveOutcome;
use super::tab::{Tab, TabId};
use super::timer::after;
use super::{Browser, Go, Message};
use crate::conflict::Prompt;
use crate::i18n::Phrase;
use crate::i18n::common::Common;
use crate::i18n::conflict::Notice;
use crate::i18n::saving as words;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stored {
    Saved(TabId, u64, SaveOutcome),
    Draft(TabId, u64, Result<(), Phrase>),
    Forgotten {
        exposed: Option<usize>,
        result: Result<(), Phrase>,
    },
    Session(Vec<u8>, Result<(), Phrase>),
    List(Pane, Result<(), Phrase>),
    WaitingDrafts(u64, Vec<PathBuf>),
}

#[derive(Debug)]
pub(super) struct Waiting {
    ids: Vec<TabId>,
    then: After,
}

#[derive(Debug)]
pub(super) enum After {
    Go(TabId, Go),
    Load(TabId),
    Close(TabId),
    RequestClose(TabId),
    CloseTabs(Vec<TabId>),
    Discard(TabId, bool),
    Vanish(TabId),
    Merge(Phrase),
}

pub(super) fn done<T>(result: Option<Result<T, Phrase>>) -> Result<T, Phrase> {
    result.unwrap_or_else(|| Err(Common::NoBackground.into()))
}

impl Tab {
    pub(super) fn is_settled(&self) -> bool {
        self.content.loaded().is_none_or(|loaded| {
            !loaded.draft_dirty && loaded.draft_writing.is_none() && loaded.saving.is_none()
        })
    }
}

impl Browser {
    pub(super) fn stored(&mut self, stored: Stored) -> Task<Message> {
        let forgotten = matches!(stored, Stored::Forgotten { .. });
        let handled = match stored {
            Stored::Saved(id, ticket, outcome) => self.after_save(id, ticket, outcome),
            Stored::Draft(id, ticket, result) => self.draft_written(id, ticket, result),
            Stored::Forgotten { exposed, result } => {
                if let Err(error) = result {
                    self.status = Some(match exposed {
                        None => error,
                        Some(0) => words::Save::DraftLeft { error }.into(),
                        Some(count) => words::Save::DraftLeftExposed { count, error }.into(),
                    });
                }
                Task::none()
            }
            Stored::Session(bytes, result) => {
                self.session_written(bytes, result);
                Task::none()
            }
            Stored::List(pane, result) => {
                self.list_written(pane, result);
                Task::none()
            }
            Stored::WaitingDrafts(ticket, _) if ticket != self.drafts_listed => Task::none(),
            Stored::WaitingDrafts(_, paths) => {
                self.waiting_drafts = paths;
                self.waiting_drafts
                    .retain(|path| !self.tabs.iter().any(|tab| same_path(tab.path(), path)));
                Task::none()
            }
        };
        if forgotten && (self.tabs.is_empty() || self.shows_blank()) {
            self.refresh_waiting_drafts();
        }
        let resumed = self.resume();
        Task::batch([handled, resumed])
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

    pub(super) fn draft_due(&mut self) -> Task<Message> {
        let Some(at) = self.draft_pending else {
            return Task::none();
        };
        let elapsed = at.elapsed();
        if elapsed < self.draft_delay {
            return after(self.draft_delay.saturating_sub(elapsed), Message::DraftDue);
        }
        self.draft_pending = None;
        self.persist_all();
        Task::none()
    }

    pub(super) fn persist_all(&mut self) {
        let ids: Vec<TabId> = self.tabs.iter().map(|tab| tab.id).collect();
        for id in ids {
            self.persist(id);
        }
    }

    pub(super) fn persist(&mut self, id: TabId) {
        let store = self.drafts.clone();
        let ticket = self.new_serial();
        let Some((path, loaded)) = self.loaded_tab_mut(id) else {
            return;
        };
        if !loaded.draft_dirty || loaded.draft_writing.is_some() {
            return;
        }
        let Some(store) = store else {
            return self.draft_failed(id, &words::Draft::NoFolder.into());
        };
        loaded.draft_dirty = false;
        loaded.draft_writing = Some(ticket);
        loaded.touched = ticket;
        let source = loaded.document.source();
        let draft = loaded
            .is_unsaved()
            .then(|| Draft::new(path.clone(), loaded.base, source.to_owned()));
        let kept = draft.is_some();
        let left = loaded.draft_left.clone();
        let target = path.clone();
        let task = self.disk.write(
            &path,
            move || {
                let written = match &draft {
                    Some(draft) => store.save(draft),
                    None => store.remove(&target),
                };
                if let (Ok(()), Some(left)) = (&written, &left) {
                    let _ = store.remove(left);
                }
                written.map_err(Phrase::from)
            },
            move |result| Message::Stored(Stored::Draft(id, ticket, done(result))),
        );
        self.defer(task);
        if !kept {
            self.rewrite_shared_draft(&path, id);
        }
    }

    fn draft_written(
        &mut self,
        id: TabId,
        ticket: u64,
        result: Result<(), Phrase>,
    ) -> Task<Message> {
        let loaded = self
            .loaded_tab_mut(id)
            .map(|(_, loaded)| loaded)
            .filter(|loaded| loaded.draft_writing == Some(ticket));
        if let Some(loaded) = loaded {
            loaded.draft_writing = None;
            match &result {
                Ok(()) => loaded.draft_left = None,
                Err(_) => loaded.draft_dirty = true,
            }
        }
        if let Err(error) = result {
            self.draft_failed(id, &error);
        }
        self.recheck(id)
    }

    fn draft_failed(&mut self, id: TabId, error: &Phrase) {
        self.status = Some(error.clone());
        let (failed, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|one| one.needs_drafts() && one.ids.contains(&id));
        self.waiting = waiting;
        for one in failed {
            self.give_up(&one.then, error.clone());
        }
        if self.exiting && !self.exit_blocked {
            self.exiting = false;
            self.exit_blocked = true;
            let problem = error.clone();
            self.status = Some(words::Draft::ExitBlocked { problem }.into());
        }
    }

    fn give_up(&mut self, then: &After, error: Phrase) {
        let status = match then {
            After::Go(..) => words::Draft::NotLeft { error }.into(),
            After::Load(id) => {
                if let Some(tab) = self.tab_mut(*id) {
                    tab.loading = None;
                }
                words::Draft::NotLeft { error }.into()
            }
            After::Close(_) | After::RequestClose(_) => words::Draft::NotClosed { error }.into(),
            After::CloseTabs(_) => words::Draft::NoneClosed { error }.into(),
            After::Vanish(id) => {
                if let Some((_, loaded)) = self.loaded_tab_mut(*id) {
                    loaded.prompt = Some(Prompt::SaveMissing { closing: false });
                }
                words::Outside::GoneWithoutDraft { error }.into()
            }
            After::Merge(_) => Notice::MergedWithoutDraft { error }.into(),
            After::Discard(..) => return,
        };
        self.status = Some(status);
    }

    pub(super) fn forget_draft(&mut self, path: &Path, except: TabId, exposed: Option<usize>) {
        if let Some(store) = self.drafts.clone() {
            let target = path.to_path_buf();
            let task = self.disk.write(
                path,
                move || store.remove(&target).map_err(Phrase::from),
                move |result| {
                    let result = done(result);
                    Message::Stored(Stored::Forgotten { exposed, result })
                },
            );
            self.defer(task);
        }
        self.rewrite_shared_draft(path, except);
    }

    fn rewrite_shared_draft(&mut self, path: &Path, except: TabId) {
        let others: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|tab| tab.id != except && tab.path() == path && tab.is_modified())
            .map(|tab| tab.id)
            .collect();
        for other in others {
            self.mark_dirty(other);
            self.persist(other);
        }
    }

    pub(super) fn mark_dirty(&mut self, id: TabId) {
        if let Some((_, loaded)) = self.loaded_tab_mut(id) {
            loaded.draft_dirty = true;
        }
    }

    pub(super) fn refresh_waiting_drafts(&mut self) {
        let ticket = self.new_serial();
        self.drafts_listed = ticket;
        let Some(store) = self.drafts.clone() else {
            self.waiting_drafts.clear();
            return;
        };
        let folder = store.dir().to_path_buf();
        let task = self.disk.read(
            &folder,
            move || {
                let drafts = store.list().unwrap_or_default();
                drafts.into_iter().map(|draft| draft.path).collect()
            },
            move |paths| {
                let paths = paths.unwrap_or_default();
                Message::Stored(Stored::WaitingDrafts(ticket, paths))
            },
        );
        self.defer(task);
    }

    pub(super) fn settle(&mut self, ids: Vec<TabId>, then: After) -> Task<Message> {
        if let After::Go(id, _) = &then {
            self.forget_waiting_go(*id);
        }
        let waiting = Waiting { ids, then };
        if self.is_ready(&waiting) {
            return self.carry_on(waiting.then);
        }
        let ids = waiting.ids.clone();
        let drafts = waiting.needs_drafts();
        self.waiting.push(waiting);
        for id in ids.into_iter().filter(|_| drafts) {
            self.persist(id);
        }
        Task::none()
    }

    pub(super) fn is_opening(&self, path: &Path) -> bool {
        let loading = self.tabs.iter().filter_map(|tab| tab.loading.as_ref());
        let mut targets = loading.map(|loading| &loading.history.current().path);
        targets.any(|target| target == path)
            || self
                .waiting
                .iter()
                .any(|one| matches!(&one.then, After::Go(_, Go::Push(entry)) if entry.path == path))
    }

    pub(super) fn forget_waiting_go(&mut self, id: TabId) {
        self.waiting
            .retain(|one| !matches!(&one.then, After::Go(other, _) if *other == id));
    }

    pub(super) fn save_failed(&mut self, id: TabId) {
        self.exiting = false;
        let (dropped, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|one| one.needs_drafts() && one.ids.contains(&id));
        self.waiting = waiting;
        for one in dropped {
            if let After::Load(id) = one.then
                && let Some(tab) = self.tab_mut(id)
            {
                tab.loading = None;
            }
        }
    }

    fn is_ready(&self, waiting: &Waiting) -> bool {
        waiting
            .ids
            .iter()
            .filter_map(|id| self.tab(*id))
            .all(|tab| {
                if waiting.needs_drafts() {
                    tab.is_settled()
                } else {
                    !tab.is_saving()
                }
            })
    }

    fn resume(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        for waiting in std::mem::take(&mut self.waiting) {
            if self.is_ready(&waiting) {
                tasks.push(self.carry_on(waiting.then));
                continue;
            }
            let ids = waiting.ids.clone();
            let drafts = waiting.needs_drafts();
            self.waiting.push(waiting);
            for id in ids.into_iter().filter(|_| drafts) {
                self.persist(id);
            }
        }
        tasks.push(self.try_exit());
        Task::batch(tasks)
    }

    fn carry_on(&mut self, then: After) -> Task<Message> {
        match then {
            After::Go(id, go) => self.go_in(id, go),
            After::Load(id) => self.load_again(id),
            After::Close(id) => self.close(id),
            After::RequestClose(id) => self.request_close(id),
            After::CloseTabs(ids) => self.remove_tabs(&ids),
            After::Discard(id, closing) => self.discard(id, closing),
            After::Vanish(id) => self.leave_vanished(id),
            After::Merge(notice) => {
                self.status = Some(notice);
                Task::none()
            }
        }
    }
}

impl Waiting {
    fn needs_drafts(&self) -> bool {
        !matches!(self.then, After::Discard(..))
    }
}
