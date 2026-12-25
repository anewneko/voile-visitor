use voile_core::bookmarks::{BookmarkError, BookmarkList, BookmarkStore, VisitLog};

use super::{Bookmarks, Pane};
use crate::browser::Browser;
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
        let bookmarks = &self.bookmarks;
        let Some(store) = &bookmarks.list_store else {
            return;
        };
        if let Err(error) = store.save_bookmarks(&bookmarks.list) {
            self.status = Some(
                words::Notice::BookmarksNotSaved {
                    error: error.into(),
                }
                .into(),
            );
        }
    }

    pub(super) fn save_visits(&mut self) {
        let bookmarks = &self.bookmarks;
        let Some(store) = &bookmarks.visits_store else {
            return;
        };
        if let Err(error) = store.save_visits(&bookmarks.visits) {
            self.status = Some(
                words::Notice::VisitsNotSaved {
                    error: error.into(),
                }
                .into(),
            );
        }
    }
}
