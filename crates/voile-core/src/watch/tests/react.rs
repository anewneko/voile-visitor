use std::fs;

use super::TempDir;
use crate::draft::{self, ContentHash};
use crate::watch::{Reaction, WatchError, react};

#[test]
fn unchanged_content_is_ignored_even_with_unsaved_edits() {
    let dir = TempDir::new("same");
    let path = dir.write("a.md", b"# a\r\n");
    let base = ContentHash::of("# a\r\n");
    assert_eq!(react(&path, base, false).unwrap(), Reaction::Ignore);
    assert_eq!(react(&path, base, true).unwrap(), Reaction::Ignore);
}

#[test]
fn our_own_save_is_ignored() {
    let dir = TempDir::new("own-save");
    let path = dir.write("a.md", b"old\n");
    let base = draft::current_hash(&path).unwrap().unwrap();
    let saved = draft::save(&path, "mine\n", base).unwrap();
    assert_eq!(react(&path, saved, false).unwrap(), Reaction::Ignore);
}

#[test]
fn external_changes_without_unsaved_edits_are_reloaded_verbatim() {
    let dir = TempDir::new("reload");
    let path = dir.write("a.md", b"old\n");
    let base = ContentHash::of("old\n");
    fs::write(&path, "\u{feff}# 新內容\r\n\r\n段落").unwrap();
    assert_eq!(
        react(&path, base, false).unwrap(),
        Reaction::Reload("\u{feff}# 新內容\r\n\r\n段落".to_owned())
    );
}

#[test]
fn external_changes_with_unsaved_edits_are_a_conflict() {
    let dir = TempDir::new("conflict");
    let path = dir.write("a.md", b"old\n");
    let base = ContentHash::of("old\n");
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(react(&path, base, true).unwrap(), Reaction::Conflict);
}

#[test]
fn deleted_files_are_missing() {
    let dir = TempDir::new("missing");
    let path = dir.write("a.md", b"old\n");
    fs::remove_file(&path).unwrap();
    let base = ContentHash::of("old\n");
    assert_eq!(react(&path, base, false).unwrap(), Reaction::Missing);
    assert_eq!(react(&path, base, true).unwrap(), Reaction::Missing);
}

#[test]
fn invalid_utf8_is_an_error_not_a_panic() {
    let dir = TempDir::new("utf8");
    let path = dir.write("a.md", &[b'a', 0xff, b'b']);
    let error = react(&path, ContentHash::of("a"), false).unwrap_err();
    assert!(matches!(error, WatchError::InvalidUtf8 { .. }));
}

#[test]
fn unreadable_paths_are_a_read_error() {
    let dir = TempDir::new("unreadable");
    let error = react(dir.path(), ContentHash::of(""), false).unwrap_err();
    assert!(matches!(error, WatchError::Read { .. }));
}
