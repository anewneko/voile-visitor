use std::path::Path;

use crate::library::paths::{is_ignored, relative_to};
use crate::library::{is_indexed_name, is_skipped_dir};

#[test]
fn only_md_and_markdown_files_are_indexed() {
    assert!(is_indexed_name("a.md"));
    assert!(is_indexed_name("筆記.MarkDown"));
    assert!(is_indexed_name("README.MD"));
    assert!(!is_indexed_name("a.mdown"));
    assert!(!is_indexed_name("a.txt"));
    assert!(!is_indexed_name("md"));
    assert!(!is_indexed_name(".hidden.md"));
    assert!(!is_indexed_name("a.md.voile-tmp"));
}

#[test]
fn hidden_folders_and_node_modules_are_skipped() {
    assert!(is_skipped_dir(".git"));
    assert!(is_skipped_dir(".obsidian"));
    assert!(is_skipped_dir("node_modules"));
    assert!(!is_skipped_dir("notes"));
    assert!(!is_skipped_dir("node_modules2"));
}

#[test]
fn paths_inside_skipped_folders_are_ignored() {
    assert!(is_ignored(".git/a.md"));
    assert!(is_ignored("a/node_modules/b/c.md"));
    assert!(is_ignored("a/.draft.md"));
    assert!(is_ignored("node_modules"));
    assert!(!is_ignored("a/b/c.md"));
}

#[test]
fn relative_paths_use_slashes_and_reject_outside_paths() {
    let root = Path::new(if cfg!(windows) { r"C:\books" } else { "/books" });
    let inside = root.join("a").join("b.md");
    assert_eq!(relative_to(root, &inside).as_deref(), Some("a/b.md"));
    assert_eq!(relative_to(root, root).as_deref(), Some(""));
    let sibling = root.with_file_name("books2").join("a.md");
    assert_eq!(relative_to(root, &sibling), None);
    let dotted = root.join("a").join("..").join("c.md");
    assert_eq!(relative_to(root, &dotted).as_deref(), Some("c.md"));
}

#[cfg(windows)]
#[test]
fn windows_paths_compare_without_case_and_with_either_slash() {
    let root = Path::new(r"C:\Books");
    assert_eq!(
        relative_to(root, Path::new("c:/books/Sub/A.md")).as_deref(),
        Some("Sub/A.md")
    );
}
