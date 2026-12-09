use std::fs;
use std::path::PathBuf;

use super::TempDir;
use crate::draft::{ContentHash, Draft, DraftError, DraftStore, Recovery};

fn draft(path: &str, text: &str, saved_at: u64) -> Draft {
    Draft {
        path: PathBuf::from(path),
        base: ContentHash::of("base"),
        text: text.to_owned(),
        saved_at,
    }
}

#[test]
fn drafts_round_trip_byte_for_byte() {
    let dir = TempDir::new("store");
    let store = DraftStore::new(dir.path().join("drafts"));
    let saved = draft(r"C:\書庫\筆記.md", "\u{feff}# 標題\r\n\r\n內文\r\n", 7);
    store.save(&saved).unwrap();
    assert_eq!(store.load(&saved.path).unwrap(), Some(saved.clone()));
    let replaced = Draft {
        text: "第二版\n".to_owned(),
        ..saved.clone()
    };
    store.save(&replaced).unwrap();
    assert_eq!(store.load(&saved.path).unwrap(), Some(replaced));
    assert_eq!(fs::read_dir(store.dir()).unwrap().count(), 1);
}

#[test]
fn missing_drafts_load_as_none_and_remove_is_idempotent() {
    let dir = TempDir::new("none");
    let store = DraftStore::new(dir.path().join("never-created"));
    let path = PathBuf::from("/a.md");
    assert_eq!(store.load(&path).unwrap(), None);
    store.remove(&path).unwrap();
    store.save(&draft("/a.md", "x", 1)).unwrap();
    store.remove(&path).unwrap();
    assert_eq!(store.load(&path).unwrap(), None);
    store.remove(&path).unwrap();
}

#[test]
fn different_paths_have_separate_drafts() {
    let dir = TempDir::new("separate");
    let store = DraftStore::new(dir.path().to_path_buf());
    store.save(&draft("/a.md", "a", 1)).unwrap();
    store.save(&draft("/b.md", "b", 2)).unwrap();
    assert_eq!(
        store.load(&PathBuf::from("/a.md")).unwrap().unwrap().text,
        "a"
    );
    assert_eq!(
        store.load(&PathBuf::from("/b.md")).unwrap().unwrap().text,
        "b"
    );
}

#[cfg(windows)]
#[test]
fn windows_paths_match_without_case() {
    let dir = TempDir::new("case");
    let store = DraftStore::new(dir.path().to_path_buf());
    store.save(&draft(r"C:\Notes\A.md", "a", 1)).unwrap();
    let loaded = store.load(&PathBuf::from(r"c:\notes\a.md")).unwrap();
    assert_eq!(loaded.unwrap().text, "a");
}

#[test]
fn list_is_newest_first_and_skips_corrupt_files() {
    let dir = TempDir::new("list");
    let store = DraftStore::new(dir.path().to_path_buf());
    store.save(&draft("/old.md", "o", 10)).unwrap();
    store.save(&draft("/new.md", "n", 20)).unwrap();
    fs::write(dir.path().join("broken.json"), b"{not json").unwrap();
    fs::write(dir.path().join("notes.txt"), b"ignored").unwrap();
    let paths: Vec<PathBuf> = store
        .list()
        .unwrap()
        .into_iter()
        .map(|draft| draft.path)
        .collect();
    assert_eq!(paths, [PathBuf::from("/new.md"), PathBuf::from("/old.md")]);
    assert_eq!(DraftStore::new(dir.path().join("none")).list().unwrap(), []);
}

#[test]
fn corrupt_draft_is_an_error_when_loaded() {
    let dir = TempDir::new("corrupt");
    let store = DraftStore::new(dir.path().to_path_buf());
    let path = PathBuf::from("/a.md");
    store.save(&draft("/a.md", "x", 1)).unwrap();
    let file = fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&file, b"\x00\x01").unwrap();
    assert!(matches!(store.load(&path), Err(DraftError::Corrupt { .. })));
}

#[test]
fn recovery_restores_only_when_the_file_is_unchanged() {
    let mut saved = Draft::new(
        PathBuf::from("/a.md"),
        ContentHash::of("原文\n"),
        "編輯\n".to_owned(),
    );
    assert!(saved.saved_at > 0);
    assert_eq!(saved.recovery("原文\n"), Recovery::Restore);
    assert_eq!(saved.recovery("AI 改過\n"), Recovery::Conflict);
    assert_eq!(saved.recovery("編輯\n"), Recovery::Obsolete);
    saved.text = "原文\n".to_owned();
    assert_eq!(saved.recovery("原文\n"), Recovery::Obsolete);
}

#[test]
fn config_dir_store_uses_a_drafts_subfolder() {
    if let Some(store) = DraftStore::in_config_dir() {
        assert!(store.dir().ends_with("drafts"));
    }
}
