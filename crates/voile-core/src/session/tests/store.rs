use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::document::Document;
use crate::link::{History, HistoryEntry, ScrollPosition};
use crate::session::{
    CursorPlace, SearchDialogState, Session, SessionError, SessionStore, SidebarState, SplitState,
    TabState, ViewPlace, WindowState,
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

pub(super) struct TempDir(PathBuf);

impl TempDir {
    pub(super) fn new() -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-session-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    pub(super) fn store(&self) -> SessionStore {
        SessionStore::new(self.0.join("nested").join("session.json"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample() -> Session {
    let document = Document::new("# 標題\n\n段落一\n\n段落二\n");
    let mut history = History::new(HistoryEntry::new(PathBuf::from("/書庫/甲.md"), None));
    history.current_mut().position = Some(ScrollPosition {
        block: 2,
        within: 40.0,
    });
    history.push(HistoryEntry::new(
        PathBuf::from("/書庫/乙.md"),
        Some("安裝".to_owned()),
    ));
    history.back();
    let reading = TabState {
        history,
        view: ViewPlace::capture(
            &document,
            ScrollPosition {
                block: 2,
                within: 40.0,
            },
        ),
        cursor: CursorPlace::capture(&document, 3),
        locked: true,
        source: false,
    };
    let missing = TabState::new(History::new(HistoryEntry::new(
        PathBuf::from("/不存在.md"),
        None,
    )));
    Session {
        window: Some(WindowState {
            width: 1200.0,
            height: 800.0,
            position: Some((40.0, 30.0)),
            maximized: true,
        }),
        tabs: vec![reading, missing],
        active: Some(1),
        dark: true,
        search: Some(SearchDialogState {
            text: "書庫 索引".to_owned(),
            library: Some(PathBuf::from("/筆記")),
            tags: vec!["rust".to_owned(), "筆記/草稿".to_owned()],
            archived: true,
        }),
        backlinks_collapsed: true,
        sidebar: SidebarState {
            hidden: true,
            expanded: vec![PathBuf::from("/筆記/notes")],
            collapsed: vec![PathBuf::from("/書庫")],
            created: vec![PathBuf::from("/筆記/空的")],
        },
        outline: None,
        zoom: Some(130),
        split: Some(SplitState {
            left: 0,
            right: 1,
            ratio: 420,
        }),
    }
}

#[test]
fn missing_files_load_as_nothing() {
    let dir = TempDir::new();
    assert!(dir.store().load().unwrap().is_none());
}

#[test]
fn sessions_round_trip_through_the_file() {
    let dir = TempDir::new();
    let store = dir.store();
    let session = sample();
    store.save(&session).unwrap();
    assert_eq!(store.load().unwrap(), Some(session));
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
}

#[test]
fn saving_replaces_the_previous_session_without_leaving_temp_files() {
    let dir = TempDir::new();
    let store = dir.store();
    store.save(&sample()).unwrap();
    store.save(&Session::default()).unwrap();
    assert_eq!(store.load().unwrap(), Some(Session::default()));
    let names: Vec<_> = fs::read_dir(store.file().parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["session.json"]);
}

#[test]
fn encoding_is_stable_for_equal_sessions() {
    assert_eq!(
        SessionStore::encode(&sample()),
        SessionStore::encode(&sample())
    );
    assert_ne!(
        SessionStore::encode(&sample()),
        SessionStore::encode(&Session::default())
    );
}

#[test]
fn corrupt_files_are_errors_not_panics() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    let cases: [&[u8]; 7] = [
        b"",
        b"{not json",
        b"\xff\xfe\x00",
        b"[]",
        b"{\"tabs\": []}",
        b"{\"version\": 1, \"tabs\": [{\"history\": {\"entries\": [], \"current\": 0}}]}",
        b"{\"version\": 1, \"tabs\": [{\"history\": {\"entries\": [{\"path\": \"/a.md\", \"anchor\": null, \"position\": null}], \"current\": 5}}]}",
    ];
    for bytes in cases {
        fs::write(store.file(), bytes).unwrap();
        let error = store.load().unwrap_err();
        assert!(matches!(error, SessionError::Corrupt { .. }), "{error}");
    }
}

#[test]
fn newer_versions_are_reported_not_misread() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(
        store.file(),
        b"{\"version\": 2, \"tabs\": \"\xe6\x96\xb0\"}",
    )
    .unwrap();
    assert!(matches!(
        store.load().unwrap_err(),
        SessionError::UnknownVersion { version: 2, .. }
    ));
}

#[test]
fn missing_optional_fields_use_defaults() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(store.file(), b"{\"version\": 1}").unwrap();
    assert_eq!(store.load().unwrap(), Some(Session::default()));
}

#[test]
fn files_written_before_the_theme_was_remembered_open_in_light_mode() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(
        store.file(),
        b"{\"version\": 1, \"window\": null, \"tabs\": [], \"active\": null}",
    )
    .unwrap();
    let session = store.load().unwrap().unwrap();
    assert!(!session.dark);
    store
        .save(&Session {
            dark: true,
            ..session
        })
        .unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"dark\": true"), "{text}");
    assert!(store.load().unwrap().unwrap().dark);
}

#[test]
fn active_index_ignores_out_of_range_values() {
    let mut session = sample();
    assert_eq!(session.active_index(), Some(1));
    session.active = Some(2);
    assert_eq!(session.active_index(), None);
}

#[test]
fn tabs_saved_before_locking_existed_open_unlocked() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(
        store.file(),
        "{\"version\": 1, \"tabs\": [{\"history\": {\"entries\": [{\"path\": \"/a.md\"}], \"current\": 0}}]}",
    )
    .unwrap();
    let session = store.load().unwrap().unwrap();
    assert!(!session.tabs[0].locked);
    store.save(&session).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(!text.contains("locked"), "{text}");
    let mut locked = session;
    locked.tabs[0].locked = true;
    store.save(&locked).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"locked\": true"), "{text}");
    assert!(store.load().unwrap().unwrap().tabs[0].locked);
}

#[test]
fn the_search_dialog_is_optional_and_keeps_its_query() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(store.file(), b"{\"version\": 1, \"tabs\": []}").unwrap();
    let session = store.load().unwrap().unwrap();
    assert_eq!(session.search, None);
    store.save(&session).unwrap();
    assert!(!fs::read_to_string(store.file()).unwrap().contains("search"));
    let open = Session {
        search: Some(SearchDialogState {
            text: "兩字".to_owned(),
            ..SearchDialogState::default()
        }),
        ..session
    };
    store.save(&open).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"search_dialog\""), "{text}");
    assert!(!text.contains("\"library\""), "{text}");
    assert!(!text.contains("\"tags\""), "{text}");
    assert!(!text.contains("\"archived\""), "{text}");
    assert_eq!(store.load().unwrap(), Some(open));
}

#[test]
fn old_special_tabs_turn_into_dialog_state_or_are_skipped() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    let old = r#"{"version": 1, "tabs": [], "active": null,
        "library": {"position": 0, "active": true},
        "search": {"position": 1, "text": "索引", "library": "/筆記", "tags": ["rust"], "archived": true},
        "bookmarks": {"position": 2, "visits": true},
        "outline": {"position": 3, "folder": "/筆記/notes", "filter": "安裝"}}"#;
    fs::write(store.file(), old).unwrap();
    let session = store.load().unwrap().unwrap();
    assert_eq!(
        session.search,
        Some(SearchDialogState {
            text: "索引".to_owned(),
            library: Some(PathBuf::from("/筆記")),
            tags: vec!["rust".to_owned()],
            archived: true,
        })
    );
    let outline = session.outline.clone().unwrap();
    assert_eq!(outline.folder, PathBuf::from("/筆記/notes"));
    assert_eq!(outline.filter, "安裝");
    store.save(&session).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(text.contains("\"search_dialog\""), "{text}");
    assert!(text.contains("\"outline_dialog\""), "{text}");
    for gone in [
        "\"position\"",
        "\"bookmarks\"",
        "\"active\": true",
        "\"search\"",
        "\"outline\"",
    ] {
        assert!(!text.contains(gone), "{gone} 不該寫出：{text}");
    }
    assert_eq!(store.load().unwrap(), Some(session));
}

#[test]
fn backlinks_open_unless_collapsed_and_are_written_only_when_collapsed() {
    let dir = TempDir::new();
    let store = dir.store();
    fs::create_dir_all(store.file().parent().unwrap()).unwrap();
    fs::write(store.file(), b"{\"version\": 1, \"tabs\": []}").unwrap();
    let session = store.load().unwrap().unwrap();
    assert!(!session.backlinks_collapsed);
    store.save(&session).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(!text.contains("backlinks_collapsed"), "{text}");
    store
        .save(&Session {
            backlinks_collapsed: true,
            ..session
        })
        .unwrap();
    assert!(store.load().unwrap().unwrap().backlinks_collapsed);
}

#[test]
fn new_tabs_keep_their_place_and_history_through_the_file() {
    let dir = TempDir::new();
    let store = dir.store();
    let mut opened = History::new(HistoryEntry::blank());
    opened.push(HistoryEntry::new(PathBuf::from("/書庫/甲.md"), None));
    opened.back();
    let session = Session {
        tabs: vec![
            TabState::new(History::new(HistoryEntry::new(
                PathBuf::from("/a.md"),
                None,
            ))),
            TabState::new(History::new(HistoryEntry::blank())),
            TabState::new(opened),
        ],
        active: Some(1),
        ..Session::default()
    };
    store.save(&session).unwrap();
    let restored = store.load().unwrap().unwrap();
    assert_eq!(restored, session);
    assert!(restored.tabs[1].history.current().blank);
    assert!(restored.tabs[2].history.can_go_forward());
    let text = fs::read_to_string(store.file()).unwrap();
    assert_eq!(text.matches("\"blank\": true").count(), 2, "{text}");
}

#[test]
fn tabs_showing_their_source_are_remembered_and_older_files_still_open() {
    let dir = TempDir::new();
    let store = dir.store();
    let mut session = Session {
        tabs: vec![TabState::new(History::new(HistoryEntry::new(
            PathBuf::from("/a.md"),
            None,
        )))],
        ..Session::default()
    };
    store.save(&session).unwrap();
    let text = fs::read_to_string(store.file()).unwrap();
    assert!(!text.contains("\"source\""), "{text}");
    assert!(!store.load().unwrap().unwrap().tabs[0].source);
    session.tabs[0].source = true;
    store.save(&session).unwrap();
    let restored = store.load().unwrap().unwrap();
    assert!(restored.tabs[0].source && !restored.tabs[0].locked);
}
