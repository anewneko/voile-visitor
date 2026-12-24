use voile_core::bookmarks::{BookmarkError, BookmarkList, BookmarkStore, VisitLog};

use super::Bookmarks;
use crate::browser::Browser;
use crate::i18n::Phrase;

impl Bookmarks {
    pub(crate) fn open(store: BookmarkStore) -> Self {
        let mut problems = Vec::new();
        let (list, frozen_list) = match store.load_bookmarks() {
            Ok(list) => (list, false),
            Err(error) => (
                BookmarkList::default(),
                recover(&error, "書籤", &mut problems),
            ),
        };
        let (visits, frozen_visits) = match store.load_visits() {
            Ok(visits) => (visits, false),
            Err(error) => (
                VisitLog::default(),
                recover(&error, "閱讀紀錄", &mut problems),
            ),
        };
        Self {
            list_store: (!frozen_list).then(|| store.clone()),
            visits_store: (!frozen_visits).then_some(store),
            list,
            visits,
            problem: (!problems.is_empty()).then(|| problems.join("\n")),
            ..Self::default()
        }
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

fn recover(error: &BookmarkError, what: &str, problems: &mut Vec<String>) -> bool {
    if matches!(error, BookmarkError::Corrupt { .. })
        && let Ok(aside) = BookmarkStore::set_aside(error.path())
    {
        problems.push(format!(
            "{what}檔已損毀，已改名為 {} 保留，並從空白開始。",
            aside.display()
        ));
        return false;
    }
    problems.push(format!("{what}無法讀取，這次不會寫入{what}：{error}"));
    true
}

impl Browser {
    pub(in crate::browser) fn load_bookmarks(&mut self) {
        if let Some(store) = BookmarkStore::in_config_dir() {
            self.bookmarks = Bookmarks::open(store);
        }
        if self.status.is_none() {
            self.status = self.bookmarks.problem().map(Phrase::pending);
        }
    }

    pub(in crate::browser) fn save_bookmarks(&mut self) {
        let bookmarks = &self.bookmarks;
        let Some(store) = &bookmarks.list_store else {
            return;
        };
        if let Err(error) = store.save_bookmarks(&bookmarks.list) {
            self.status = Some(Phrase::pending(format!("無法寫入書籤：{error}")));
        }
    }

    pub(super) fn save_visits(&mut self) {
        let bookmarks = &self.bookmarks;
        let Some(store) = &bookmarks.visits_store else {
            return;
        };
        if let Err(error) = store.save_visits(&bookmarks.visits) {
            self.status = Some(Phrase::pending(format!("無法寫入閱讀紀錄：{error}")));
        }
    }
}
