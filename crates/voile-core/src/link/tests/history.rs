use std::path::PathBuf;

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
    history.push(HistoryEntry::new(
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
