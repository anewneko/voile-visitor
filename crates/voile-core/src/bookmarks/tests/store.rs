use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::bookmarks::{Bookmark, BookmarkError, BookmarkList, BookmarkStore, Visit, VisitLog};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-bookmarks-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn store(&self) -> BookmarkStore {
        BookmarkStore::new(self.0.join("nested"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample_bookmarks() -> BookmarkList {
    BookmarkList::new(vec![
        Bookmark {
            path: PathBuf::from("/書庫/甲.md"),
            anchor: Some("安裝".to_owned()),
            section: Some("安裝".to_owned()),
            title: Some("甲".to_owned()),
            added: 100,
        },
        Bookmark {
            path: PathBuf::from("/書庫/乙.md"),
            anchor: None,
            section: None,
            title: None,
            added: 50,
        },
    ])
}

#[test]
fn missing_files_load_as_empty() {
    let dir = TempDir::new();
    let store = dir.store();
    assert!(store.load_bookmarks().unwrap().is_empty());
    assert!(store.load_visits().unwrap().is_empty());
}

#[test]
fn bookmarks_and_visits_round_trip_through_their_own_files() {
    let dir = TempDir::new();
    let store = dir.store();
    let bookmarks = sample_bookmarks();
    let visits = VisitLog::new(vec![Visit {
        path: PathBuf::from("/書庫/甲.md"),
        title: Some("甲".to_owned()),
        at: 200,
    }]);
    store.save_bookmarks(&bookmarks).unwrap();
    store.save_visits(&visits).unwrap();
    assert_eq!(store.load_bookmarks().unwrap(), bookmarks);
    assert_eq!(store.load_visits().unwrap(), visits);
    let text = fs::read_to_string(store.bookmarks_file()).unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
    assert!(!text.contains("\"section\": null"), "{text}");
    assert!(
        fs::read_to_string(store.visits_file())
            .unwrap()
            .contains("\"visits\"")
    );
}

#[test]
fn corrupt_files_are_reported_and_can_be_set_aside() {
    let dir = TempDir::new();
    let store = dir.store();
    store.save_bookmarks(&sample_bookmarks()).unwrap();
    fs::write(store.bookmarks_file(), b"{ not json").unwrap();
    let error = store.load_bookmarks().unwrap_err();
    assert!(matches!(error, BookmarkError::Corrupt { .. }), "{error}");
    assert_eq!(error.path(), store.bookmarks_file());
    let aside = BookmarkStore::set_aside(error.path()).unwrap();
    assert_eq!(aside, dir.0.join("nested").join("bookmarks.json.bad"));
    assert_eq!(fs::read(&aside).unwrap(), b"{ not json");
    assert!(store.load_bookmarks().unwrap().is_empty());
}

#[test]
fn files_from_a_newer_version_are_refused() {
    let dir = TempDir::new();
    let store = dir.store();
    store.save_visits(&VisitLog::default()).unwrap();
    fs::write(store.visits_file(), b"{\"version\": 2, \"visits\": []}").unwrap();
    assert!(matches!(
        store.load_visits(),
        Err(BookmarkError::UnknownVersion { version: 2, .. })
    ));
}

#[test]
fn unknown_fields_are_ignored() {
    let dir = TempDir::new();
    let store = dir.store();
    store.save_bookmarks(&BookmarkList::default()).unwrap();
    fs::write(
        store.bookmarks_file(),
        "{\"version\": 1, \"bookmarks\": [{\"path\": \"/a.md\", \"color\": \"red\"}], \"extra\": 1}",
    )
    .unwrap();
    let list = store.load_bookmarks().unwrap();
    assert_eq!(list.entries()[0].path, PathBuf::from("/a.md"));
    assert_eq!(list.entries()[0].added, 0);
}
