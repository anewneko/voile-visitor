use std::path::PathBuf;

use crate::bookmarks::{Bookmark, BookmarkList};
use crate::document::Document;

const SOURCE: &str = "# 指南\n\n前言\n\n## 安裝 步驟\n\n說明\n\n更多說明\n\n## 設定\n\n內容\n";

fn bookmark(path: &str) -> Bookmark {
    Bookmark {
        path: PathBuf::from(path),
        anchor: None,
        section: None,
        title: None,
        added: 0,
    }
}

#[test]
fn capture_points_at_the_section_shown_at_the_top() {
    let document = Document::new(SOURCE);
    let bookmark = Bookmark::capture(PathBuf::from("/書庫/指南.md"), &document, 4, 7);
    assert_eq!(bookmark.anchor.as_deref(), Some("安裝-步驟"));
    assert_eq!(bookmark.section.as_deref(), Some("安裝 步驟"));
    assert_eq!(bookmark.title.as_deref(), Some("指南"));
    assert_eq!(bookmark.added, 7);
    let heading = Bookmark::capture(PathBuf::from("/a.md"), &document, 5, 0);
    assert_eq!(heading.anchor.as_deref(), Some("設定"));
}

#[test]
fn capture_at_the_top_or_before_any_heading_points_at_the_whole_document() {
    let document = Document::new(SOURCE);
    let top = Bookmark::capture(PathBuf::from("/a.md"), &document, 0, 0);
    assert_eq!((top.anchor, top.section), (None, None));
    let plain = Document::new("開頭\n\n第二段\n\n# 後來的標題\n");
    let before = Bookmark::capture(PathBuf::from("/a.md"), &plain, 1, 0);
    assert_eq!(before.anchor, None);
    assert_eq!(before.title.as_deref(), Some("後來的標題"));
}

#[test]
fn display_title_falls_back_to_the_file_stem() {
    assert_eq!(bookmark("/書庫/筆記.md").display_title(), "筆記");
    let titled = Bookmark {
        title: Some("  標題  ".to_owned()),
        ..bookmark("/書庫/筆記.md")
    };
    assert_eq!(titled.display_title(), "標題");
}

#[test]
fn one_bookmark_per_document_with_the_newest_first() {
    let mut list = BookmarkList::default();
    list.add(bookmark("/a.md"));
    list.add(bookmark("/b.md"));
    list.add(Bookmark {
        anchor: Some("x".to_owned()),
        ..bookmark("/A.md")
    });
    let paths: Vec<_> = list.entries().iter().map(|b| b.path.clone()).collect();
    if cfg!(windows) {
        assert_eq!(paths, [PathBuf::from("/A.md"), PathBuf::from("/b.md")]);
        assert_eq!(
            list.get(&PathBuf::from("/a.md")).unwrap().anchor.as_deref(),
            Some("x")
        );
    }
    assert!(list.contains(&PathBuf::from("/b.md")));
    assert!(list.remove(&PathBuf::from("/b.md")));
    assert!(!list.remove(&PathBuf::from("/b.md")));
    assert!(!list.contains(&PathBuf::from("/b.md")));
}

#[test]
fn new_lists_drop_duplicate_documents() {
    let list = BookmarkList::new(vec![
        bookmark("/a.md"),
        bookmark("/b.md"),
        bookmark("/a.md"),
    ]);
    assert_eq!(list.len(), 2);
}

#[test]
fn relocate_moves_the_bookmark_and_keeps_its_anchor() {
    let mut list = BookmarkList::default();
    list.add(Bookmark {
        anchor: Some("設定".to_owned()),
        ..bookmark("/書庫/a.md")
    });
    assert!(list.relocate(
        &PathBuf::from("/書庫/a.md"),
        &PathBuf::from("/書庫/子/新.md")
    ));
    assert!(!list.relocate(&PathBuf::from("/書庫/a.md"), &PathBuf::from("/書庫/x.md")));
    let moved = list.get(&PathBuf::from("/書庫/子/新.md")).unwrap();
    assert_eq!(moved.anchor.as_deref(), Some("設定"));
    assert!(!list.contains(&PathBuf::from("/書庫/a.md")));
}

#[test]
fn relocate_onto_an_existing_bookmark_keeps_one() {
    let mut list = BookmarkList::default();
    list.add(bookmark("/b.md"));
    list.add(bookmark("/a.md"));
    list.relocate(&PathBuf::from("/a.md"), &PathBuf::from("/b.md"));
    assert_eq!(list.len(), 1);
}

#[test]
fn filters_match_every_word_in_title_section_or_path() {
    let bookmark = Bookmark {
        title: Some("Rust 指南".to_owned()),
        section: Some("安裝 步驟".to_owned()),
        ..bookmark("/書庫/docs/guide.md")
    };
    assert!(bookmark.matches(""));
    assert!(bookmark.matches("rust"));
    assert!(bookmark.matches("指南 docs"));
    assert!(bookmark.matches("\"安裝 步驟\""));
    assert!(!bookmark.matches("rust 設定"));
}
