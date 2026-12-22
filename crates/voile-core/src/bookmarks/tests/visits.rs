use std::path::{Path, PathBuf};

use crate::bookmarks::{VISIT_LIMIT, Visit, VisitLog};
use crate::document::Document;

fn visit(path: &str, at: u64) -> Visit {
    Visit {
        path: PathBuf::from(path),
        title: None,
        at,
    }
}

fn paths(log: &VisitLog) -> Vec<PathBuf> {
    log.entries()
        .iter()
        .map(|visit| visit.path.clone())
        .collect()
}

#[test]
fn new_visits_take_the_title_of_the_document() {
    let document = Document::new("---\ntitle: 前言\n---\n\n# 標題\n");
    let visit = Visit::new(PathBuf::from("/書庫/a.md"), &document, 9);
    assert_eq!(visit.title.as_deref(), Some("前言"));
    assert_eq!(visit.display_title(), "前言");
    assert_eq!(visit.at, 9);
}

#[test]
fn recording_moves_the_document_to_the_front_once() {
    let mut log = VisitLog::default();
    log.record(visit("/a.md", 1));
    log.record(visit("/b.md", 2));
    log.record(visit("/a.md", 3));
    assert_eq!(
        paths(&log),
        [PathBuf::from("/a.md"), PathBuf::from("/b.md")]
    );
    assert_eq!(log.entries()[0].at, 3);
}

#[test]
fn the_log_keeps_only_the_most_recent_documents() {
    let mut log = VisitLog::default();
    for index in 0..VISIT_LIMIT + 5 {
        log.record(visit(&format!("/{index}.md"), index as u64));
    }
    assert_eq!(log.len(), VISIT_LIMIT);
    assert_eq!(
        log.entries()[0].path,
        PathBuf::from(format!("/{}.md", VISIT_LIMIT + 4))
    );
    assert!(
        !log.entries()
            .iter()
            .any(|visit| visit.path == Path::new("/4.md"))
    );
}

#[test]
fn new_logs_sort_by_time_and_drop_duplicates() {
    let log = VisitLog::new(vec![
        visit("/a.md", 1),
        visit("/b.md", 5),
        visit("/a.md", 3),
    ]);
    assert_eq!(
        paths(&log),
        [PathBuf::from("/b.md"), PathBuf::from("/a.md")]
    );
    assert_eq!(log.entries()[1].at, 3);
}

#[test]
fn remove_and_clear() {
    let mut log = VisitLog::new(vec![visit("/a.md", 1), visit("/b.md", 2)]);
    assert!(log.remove(&PathBuf::from("/a.md")));
    assert!(!log.remove(&PathBuf::from("/a.md")));
    assert_eq!(log.len(), 1);
    log.clear();
    assert!(log.is_empty());
}

#[test]
fn relocate_keeps_the_newer_visit() {
    let mut log = VisitLog::new(vec![
        visit("/a.md", 5),
        visit("/b.md", 2),
        visit("/c.md", 1),
    ]);
    assert!(log.relocate(&PathBuf::from("/a.md"), &PathBuf::from("/b.md")));
    assert_eq!(
        paths(&log),
        [PathBuf::from("/b.md"), PathBuf::from("/c.md")]
    );
    assert_eq!(log.entries()[0].at, 5);
    assert!(!log.relocate(&PathBuf::from("/a.md"), &PathBuf::from("/d.md")));
}

#[test]
fn filters_match_title_or_path() {
    let visit = Visit {
        title: Some("讀書筆記".to_owned()),
        ..visit("/書庫/notes/a.md", 0)
    };
    assert!(visit.matches("筆記"));
    assert!(visit.matches("NOTES"));
    assert!(!visit.matches("筆記 其他"));
}
