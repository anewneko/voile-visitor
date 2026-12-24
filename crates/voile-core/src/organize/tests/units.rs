use std::path::{Path, PathBuf};

use crate::bookmarks::{Bookmark, BookmarkList};
use crate::document::Document;
use crate::language::Language;
use crate::link::{History, HistoryEntry, ScrollPosition};
use crate::organize::{
    AnchorMap, Destination, DocumentMap, Lookup, enclosing_heading, file_name_for, heading_levels,
    section,
};

fn path(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

fn map() -> AnchorMap {
    AnchorMap {
        documents: vec![
            DocumentMap {
                path: path("a.md"),
                replaced_by: None,
                headings: vec![
                    (
                        "安裝-步驟".to_owned(),
                        Destination::new(&path("b.md"), Some("安裝-步驟")),
                    ),
                    (
                        "留下".to_owned(),
                        Destination::new(&path("a.md"), Some("留下")),
                    ),
                ],
            },
            DocumentMap {
                path: path("c.md"),
                replaced_by: Some(Destination::new(&path("b.md"), Some("丙"))),
                headings: vec![("丙".to_owned(), Destination::new(&path("b.md"), Some("丙")))],
            },
        ],
    }
}

fn remap(path: &Path, anchor: Option<&str>) -> Option<(PathBuf, Option<String>)> {
    map()
        .moved(path, anchor)
        .map(|destination| (destination.path, destination.anchor))
}

#[test]
fn lookups_accept_loose_anchors_and_report_unknown_ones() {
    let map = map();
    let moved = Lookup::Moved(Destination::new(&path("b.md"), Some("安裝-步驟")));
    assert_eq!(map.lookup(&path("a.md"), Some("安裝 步驟")), moved);
    assert_eq!(map.lookup(&path("a.md"), Some("留下")), Lookup::Unchanged);
    assert_eq!(map.lookup(&path("a.md"), None), Lookup::Unchanged);
    assert_eq!(
        map.lookup(&path("a.md"), Some("沒有")),
        Lookup::Unknown(None)
    );
    assert_eq!(
        map.lookup(&path("c.md"), Some("沒有")),
        Lookup::Unknown(Some(Destination::new(&path("b.md"), Some("沒有"))))
    );
    assert_eq!(
        map.moved(&path("c.md"), None),
        Some(Destination::new(&path("b.md"), Some("丙")))
    );
    assert_eq!(map.lookup(&path("x.md"), None), Lookup::Unchanged);
}

#[test]
fn histories_follow_the_map() {
    let mut first = HistoryEntry::new(path("a.md"), Some("安裝-步驟".to_owned()));
    first.position = Some(ScrollPosition {
        block: 3,
        within: 0.0,
    });
    let mut kept = HistoryEntry::new(path("a.md"), None);
    kept.position = first.position;
    let mut history = History::new(first);
    history.push(kept.clone());
    history.push(HistoryEntry::new(path("c.md"), None));
    assert!(history.remap(remap));
    let entries = history.entries();
    assert_eq!(entries[0].path, path("b.md"));
    assert_eq!(entries[0].position, None);
    assert_eq!(entries[1], kept);
    assert_eq!(entries[2].anchor.as_deref(), Some("丙"));
    assert!(!history.remap(remap));
}

#[test]
fn the_current_page_can_stay_in_its_document() {
    let mut earlier = HistoryEntry::new(path("a.md"), Some("安裝-步驟".to_owned()));
    earlier.position = Some(ScrollPosition {
        block: 3,
        within: 0.0,
    });
    let mut current = earlier.clone();
    current.position = Some(ScrollPosition {
        block: 5,
        within: 0.0,
    });
    let mut history = History::new(earlier);
    history.push(HistoryEntry::new(path("c.md"), None));
    history.push(current.clone());
    assert!(history.remap_staying(remap));
    let entries = history.entries();
    assert_eq!(entries[0].path, path("b.md"));
    assert_eq!(entries[1].anchor.as_deref(), Some("丙"));
    assert_eq!(entries[2].path, path("a.md"));
    assert_eq!(entries[2].anchor, None);
    assert_eq!(entries[2].position, current.position);
    assert!(!history.remap_staying(remap));
}

#[test]
fn bookmarks_follow_the_map() {
    let bookmark = |name: &str, anchor: Option<&str>| Bookmark {
        path: path(name),
        anchor: anchor.map(str::to_owned),
        section: anchor.map(str::to_owned),
        title: None,
        added: 0,
    };
    let mut list = BookmarkList::new(vec![
        bookmark("a.md", Some("安裝-步驟")),
        bookmark("c.md", None),
    ]);
    assert!(list.remap(remap));
    assert_eq!(list.len(), 1);
    assert_eq!(list.entries()[0].path, path("b.md"));
    assert_eq!(list.entries()[0].anchor.as_deref(), Some("安裝-步驟"));
}

#[test]
fn file_names_drop_forbidden_characters() {
    assert_eq!(
        file_name_for(" 安裝：a/b?. ", Language::TraditionalChinese),
        "安裝：ab"
    );
    assert_eq!(file_name_for("...", Language::TraditionalChinese), "未命名");
    assert_eq!(
        file_name_for(&"字".repeat(100), Language::TraditionalChinese)
            .chars()
            .count(),
        80
    );
}

#[test]
fn sections_end_at_the_next_heading_of_the_same_level() {
    let document = Document::new("前言\n\n# 甲\n\n## 乙\n\n文\n\n# 丙\n");
    assert_eq!(section(&document, 1), 1..4);
    assert_eq!(section(&document, 2), 2..4);
    assert_eq!(section(&document, 0), 0..0);
    assert_eq!(enclosing_heading(&document, 3), Some(2));
    assert_eq!(enclosing_heading(&document, 0), None);
    assert_eq!(heading_levels(&document), [(1, 2), (2, 1)]);
}
