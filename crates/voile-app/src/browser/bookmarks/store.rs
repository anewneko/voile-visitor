use voile_core::bookmarks::{BookmarkError, BookmarkList, BookmarkStore, VisitLog};

use super::{Bookmarks, Pane, Progress};
use crate::browser::drafting::{Stored, done};
use crate::browser::{Browser, Message};
use crate::i18n::{Phrase, bookmarks as words};

impl Bookmarks {
    pub(crate) fn open(store: BookmarkStore) -> Self {
        let (list, frozen_list, list_problem) = match store.load_bookmarks() {
            Ok(list) => (list, false, None),
            Err(error) => {
                let (frozen, problem) = recover(error, Pane::Bookmarks);
                (BookmarkList::default(), frozen, Some(problem))
            }
        };
        let (visits, frozen_visits, visits_problem) = match store.load_visits() {
            Ok(visits) => (visits, false, None),
            Err(error) => {
                let (frozen, problem) = recover(error, Pane::Visits);
                (VisitLog::default(), frozen, Some(problem))
            }
        };
        let problem = match (list_problem, visits_problem) {
            (Some(bookmarks), Some(visits)) => {
                Some(words::Problem::Both { bookmarks, visits }.into())
            }
            (bookmarks, visits) => bookmarks.or(visits),
        };
        Self {
            list_store: (!frozen_list).then(|| store.clone()),
            visits_store: (!frozen_visits).then_some(store),
            list,
            visits,
            problem,
            ..Self::default()
        }
    }

    pub(in crate::browser) fn is_writing(&self) -> bool {
        [self.list_progress, self.visits_progress]
            .iter()
            .any(|progress| *progress != Progress::Idle)
    }

    fn progress(&mut self, pane: Pane) -> &mut Progress {
        match pane {
            Pane::Bookmarks => &mut self.list_progress,
            Pane::Visits => &mut self.visits_progress,
        }
    }

    pub(crate) fn problem(&self) -> Option<&Phrase> {
        self.problem.as_ref()
    }
}

fn recover(error: BookmarkError, pane: Pane) -> (bool, Phrase) {
    if matches!(error, BookmarkError::Corrupt { .. })
        && let Ok(aside) = BookmarkStore::set_aside(error.path())
    {
        let path = aside.display().to_string();
        let problem = match pane {
            Pane::Bookmarks => words::Problem::BookmarksCorrupt { path },
            Pane::Visits => words::Problem::VisitsCorrupt { path },
        };
        return (false, problem.into());
    }
    let error = error.into();
    let problem = match pane {
        Pane::Bookmarks => words::Problem::BookmarksUnreadable { error },
        Pane::Visits => words::Problem::VisitsUnreadable { error },
    };
    (true, problem.into())
}

impl Browser {
    pub(in crate::browser) fn load_bookmarks(&mut self) {
        if let Some(store) = BookmarkStore::in_config_dir() {
            self.bookmarks = Bookmarks::open(store);
        }
        if self.status.is_none() {
            self.status = self.bookmarks.problem().cloned();
        }
    }

    pub(in crate::browser) fn save_bookmarks(&mut self) {
        self.save_list(Pane::Bookmarks);
    }

    pub(super) fn save_visits(&mut self) {
        self.save_list(Pane::Visits);
    }

    fn save_list(&mut self, pane: Pane) {
        let bookmarks = &mut self.bookmarks;
        let progress = bookmarks.progress(pane);
        if *progress != Progress::Idle {
            *progress = Progress::Outdated;
            return;
        }
        let task = match pane {
            Pane::Bookmarks => bookmarks.list_store.clone().map(|store| {
                let list = bookmarks.list.clone();
                let file = store.bookmarks_file();
                let work = move || store.save_bookmarks(&list).map_err(Phrase::from);
                self.disk
                    .write(&file, work, move |result| written(pane, result))
            }),
            Pane::Visits => bookmarks.visits_store.clone().map(|store| {
                let visits = bookmarks.visits.clone();
                let file = store.visits_file();
                let work = move || store.save_visits(&visits).map_err(Phrase::from);
                self.disk
                    .write(&file, work, move |result| written(pane, result))
            }),
        };
        if let Some(task) = task {
            *self.bookmarks.progress(pane) = Progress::Writing;
            self.defer(task);
        }
    }

    pub(in crate::browser) fn list_written(&mut self, pane: Pane, result: Result<(), Phrase>) {
        let progress = std::mem::take(self.bookmarks.progress(pane));
        if let Err(error) = result {
            self.status = Some(match pane {
                Pane::Bookmarks => words::Notice::BookmarksNotSaved { error }.into(),
                Pane::Visits => words::Notice::VisitsNotSaved { error }.into(),
            });
        }
        if progress == Progress::Outdated {
            self.save_list(pane);
        }
    }
}

fn written(pane: Pane, result: Option<Result<(), Phrase>>) -> Message {
    Message::Stored(Stored::List(pane, done(result)))
}
