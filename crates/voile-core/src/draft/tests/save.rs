use std::fs;

use super::TempDir;
use crate::document::Document;
use crate::draft::{ContentHash, SaveError, current_hash, save, save_anyway};

#[test]
fn saving_an_unchanged_file_writes_and_returns_the_new_hash() {
    let dir = TempDir::new("save");
    let path = dir.write("a.md", b"old\r\n");
    let base = ContentHash::of(Document::open(&path).unwrap().source());
    let saved = save(&path, "new\r\n", base).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new\r\n");
    assert_eq!(saved, ContentHash::of("new\r\n"));
    assert_eq!(current_hash(&path).unwrap(), Some(saved));
}

#[test]
fn external_changes_are_a_conflict_and_nothing_is_written() {
    let dir = TempDir::new("conflict");
    let path = dir.write("a.md", b"old\n");
    let base = current_hash(&path).unwrap().unwrap();
    fs::write(&path, b"changed by AI\n").unwrap();
    let error = save(&path, "mine\n", base).unwrap_err();
    assert!(
        matches!(error, SaveError::Conflict { current, .. } if current == ContentHash::of("changed by AI\n"))
    );
    assert_eq!(fs::read(&path).unwrap(), b"changed by AI\n");
    save_anyway(&path, "mine\n").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"mine\n");
}

#[test]
fn external_change_to_the_same_text_is_not_a_conflict() {
    let dir = TempDir::new("same");
    let path = dir.write("a.md", b"old\n");
    let base = ContentHash::of("old\n");
    fs::write(&path, b"mine\n").unwrap();
    assert_eq!(
        save(&path, "mine\n", base).unwrap(),
        ContentHash::of("mine\n")
    );
}

#[test]
fn deleted_files_are_reported_and_can_be_recreated() {
    let dir = TempDir::new("missing");
    let path = dir.write("a.md", b"old\n");
    let base = ContentHash::of("old\n");
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        save(&path, "mine\n", base),
        Err(SaveError::Missing { .. })
    ));
    assert!(!path.exists());
    save_anyway(&path, "mine\n").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"mine\n");
}

#[test]
fn unreadable_targets_are_errors() {
    let dir = TempDir::new("unreadable");
    assert!(matches!(
        save(dir.path(), "x", ContentHash::of("")),
        Err(SaveError::Read { .. })
    ));
}
