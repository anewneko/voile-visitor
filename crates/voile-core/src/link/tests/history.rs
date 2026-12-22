use std::path::{Path, PathBuf};

use crate::link::{History, HistoryEntry, HistoryError, ScrollPosition};

fn entry(name: &str) -> HistoryEntry {
    HistoryEntry::new(PathBuf::from(name), None)
}

fn paths(history: &History) -> Vec<String> {
    history
        .entries()
        .iter()
        .map(|entry| entry.path.display().to_string())
        .collect()
}

#[test]
fn new_history_has_one_page_and_nowhere_to_go() {
    let mut history = History::new(entry("a.md"));
    assert_eq!(history.current().path, PathBuf::from("a.md"));
    assert!(!history.can_go_back());
    assert!(!history.can_go_forward());
    assert_eq!(history.back(), None);
    assert_eq!(history.forward(), None);
    assert_eq!(history.current_index(), 0);
}

#[test]
fn back_and_forward_move_between_pages() {
    let mut history = History::new(entry("a.md"));
    history.push(entry("b.md"));
    history.push(entry("c.md"));
    assert_eq!(
        history.back().map(|e| e.path.clone()),
        Some(PathBuf::from("b.md"))
    );
    assert_eq!(
        history.back().map(|e| e.path.clone()),
        Some(PathBuf::from("a.md"))
    );
    assert!(history.back().is_none());
    assert_eq!(history.current_index(), 0);
    assert_eq!(
        history.forward().map(|e| e.path.clone()),
        Some(PathBuf::from("b.md"))
    );
    assert!(history.can_go_back() && history.can_go_forward());
}

#[test]
fn pushing_after_going_back_discards_forward_pages() {
    let mut history = History::new(entry("a.md"));
    history.push(entry("b.md"));
    history.push(entry("c.md"));
    history.back();
    history.back();
    history.push(entry("d.md"));
    assert_eq!(paths(&history), ["a.md", "d.md"]);
    assert_eq!(history.current_index(), 1);
    assert!(!history.can_go_forward());
}

#[test]
fn scroll_position_is_kept_per_page() {
    let mut history = History::new(entry("a.md"));
    history.current_mut().position = Some(ScrollPosition {
        block: 12,
        within: 3.5,
    });
    history.push(HistoryEntry::new(
        PathBuf::from("a.md"),
        Some("表格".to_owned()),
    ));
    let previous = history.back().cloned().expect("有上一頁");
    assert_eq!(
        previous.position,
        Some(ScrollPosition {
            block: 12,
            within: 3.5,
        })
    );
    assert_eq!(
        history.forward().and_then(|e| e.anchor.clone()),
        Some("表格".to_owned())
    );
}

#[test]
fn history_round_trips_through_json() {
    let mut history = History::new(entry("筆記/a b.md"));
    history.push(HistoryEntry::linked(
        PathBuf::from("中文.md"),
        Some("安裝".to_owned()),
    ));
    history.current_mut().position = Some(ScrollPosition {
        block: 4,
        within: 20.0,
    });
    history.back();
    let json = serde_json::to_string(&history).expect("可序列化");
    let restored: History = serde_json::from_str(&json).expect("可還原");
    assert_eq!(restored, history);
    assert!(restored.entries()[1].linked);
}

#[test]
fn only_linked_pages_need_a_markdown_extension() {
    for name in ["a.md", "b.MARKDOWN", "c.txt", "沒有副檔名", "d.png"] {
        assert!(
            HistoryEntry::new(PathBuf::from(name), None).is_openable(),
            "{name}"
        );
    }
    for name in ["a.md", "b.MARKDOWN"] {
        assert!(
            HistoryEntry::linked(PathBuf::from(name), None).is_openable(),
            "{name}"
        );
    }
    for name in ["c.txt", "沒有副檔名", "d.png"] {
        assert!(
            !HistoryEntry::linked(PathBuf::from(name), None).is_openable(),
            "{name}"
        );
    }
}

#[test]
fn pages_saved_before_links_were_marked_count_as_opened_by_the_user() {
    let old = r#"{"entries":[{"path":"a.txt","anchor":null,"position":null}],"current":0}"#;
    let history: History = serde_json::from_str(old).expect("舊格式可讀");
    assert!(!history.current().linked);
    let json = serde_json::to_string(&history).expect("可序列化");
    assert!(!json.contains("linked"), "{json}");
}

#[test]
fn invalid_history_data_is_rejected() {
    assert_eq!(History::from_parts(Vec::new(), 0), Err(HistoryError::Empty));
    assert_eq!(
        History::from_parts(vec![entry("a.md")], 1),
        Err(HistoryError::CurrentOutOfRange { current: 1, len: 1 })
    );
    let empty = r#"{"entries":[],"current":0}"#;
    assert!(serde_json::from_str::<History>(empty).is_err());
    let out_of_range = r#"{"entries":[{"path":"a.md","anchor":null,"position":null}],"current":3}"#;
    assert!(serde_json::from_str::<History>(out_of_range).is_err());
}

#[test]
fn relocating_rewrites_every_page_of_the_moved_document() {
    let mut history = History::new(entry("a.md"));
    history.push(HistoryEntry::linked(
        PathBuf::from("b.md"),
        Some("節".to_owned()),
    ));
    history.current_mut().position = Some(ScrollPosition {
        block: 3,
        within: 1.0,
    });
    history.push(entry("a.md"));
    history.back();
    assert!(history.relocate(Path::new("a.md"), Path::new("子/新.md"), false));
    assert_eq!(paths(&history), ["子/新.md", "b.md", "子/新.md"]);
    assert!(history.relocate(Path::new("b.md"), Path::new("c.md"), false));
    let current = history.current();
    assert_eq!(current.path, PathBuf::from("c.md"));
    assert_eq!(current.anchor.as_deref(), Some("節"));
    assert!(current.linked);
    assert_eq!(current.position.map(|position| position.block), Some(3));
    assert!(!history.relocate(Path::new("a.md"), Path::new("d.md"), false));
}

#[test]
fn relocating_can_leave_the_current_page_alone() {
    let mut history = History::new(entry("a.md"));
    history.push(entry("b.md"));
    history.push(entry("a.md"));
    assert!(history.relocate(Path::new("a.md"), Path::new("新.md"), true));
    assert_eq!(paths(&history), ["新.md", "b.md", "a.md"]);
    assert!(!history.relocate(Path::new("a.md"), Path::new("新.md"), true));
}

#[cfg(windows)]
#[test]
fn relocating_ignores_case_and_slashes_on_windows() {
    let mut history = History::new(entry(r"C:\書\A.md"));
    assert!(history.relocate(Path::new("c:/書/a.md"), Path::new(r"C:\書\b.md"), false));
    assert_eq!(history.current().path, PathBuf::from(r"C:\書\b.md"));
}

#[test]
fn a_new_tab_page_is_blank_and_leads_to_documents() {
    let blank = HistoryEntry::blank();
    assert!(blank.blank);
    assert_eq!(blank.path, PathBuf::new());
    assert!(!entry("a.md").blank);
    let mut history = History::new(blank.clone());
    history.push(entry("a.md"));
    assert_eq!(history.back(), Some(&blank));
    assert!(!history.can_go_back());
    assert_eq!(
        history.forward().map(|e| e.path.clone()),
        Some(PathBuf::from("a.md"))
    );
}

#[test]
fn relocating_never_touches_the_new_tab_page() {
    let mut history = History::new(HistoryEntry::blank());
    history.push(entry("a.md"));
    assert!(history.relocate(Path::new("a.md"), Path::new("b.md"), false));
    assert!(!history.relocate(Path::new(""), Path::new("c.md"), false));
    history.back();
    assert!(!history.relocate(Path::new(""), Path::new("c.md"), true));
    assert_eq!(history.entries()[0], HistoryEntry::blank());
    assert_eq!(paths(&history), ["", "b.md"]);
}

#[test]
fn new_tab_pages_round_trip_and_documents_do_not_mention_them() {
    let mut history = History::new(HistoryEntry::blank());
    history.push(entry("a.md"));
    let json = serde_json::to_string(&history).expect("可序列化");
    assert_eq!(json.matches("blank").count(), 1, "{json}");
    let restored: History = serde_json::from_str(&json).expect("可還原");
    assert_eq!(restored, history);
    let old = r#"{"entries":[{"path":"a.md","anchor":null,"position":null}],"current":0}"#;
    let history: History = serde_json::from_str(old).expect("舊格式可讀");
    assert!(!history.current().blank);
}

#[test]
fn versions_without_new_tabs_read_them_as_an_empty_path() {
    #[derive(serde::Deserialize)]
    struct OldEntry {
        path: PathBuf,
    }
    #[derive(serde::Deserialize)]
    struct OldHistory {
        entries: Vec<OldEntry>,
        current: usize,
    }
    let mut history = History::new(HistoryEntry::blank());
    history.push(entry("a.md"));
    let json = serde_json::to_string(&history).expect("可序列化");
    let old: OldHistory = serde_json::from_str(&json).expect("舊版可讀");
    let paths: Vec<PathBuf> = old.entries.into_iter().map(|entry| entry.path).collect();
    assert_eq!(paths, [PathBuf::new(), PathBuf::from("a.md")]);
    assert_eq!(old.current, 1);
}
