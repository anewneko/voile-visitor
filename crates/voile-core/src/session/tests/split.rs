use std::path::PathBuf;

use crate::link::{History, HistoryEntry};
use crate::session::{Session, SessionStore, SplitState, TabState};

fn session(split: Option<SplitState>) -> Session {
    let tab =
        |name: &str| TabState::new(History::new(HistoryEntry::new(PathBuf::from(name), None)));
    Session {
        tabs: vec![tab("/甲.md"), tab("/乙.md"), tab("/丙.md")],
        active: Some(2),
        split,
        ..Session::default()
    }
}

fn state(left: usize, right: usize, ratio: u16) -> SplitState {
    SplitState { left, right, ratio }
}

#[test]
fn a_split_survives_a_round_trip() {
    let original = session(Some(state(0, 2, 420)));
    let bytes = SessionStore::encode(&original);
    let read: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        read["split"],
        serde_json::json!({ "left": 0, "right": 2, "ratio": 420 })
    );
    let read: Session = serde_json::from_value(read).unwrap();
    assert_eq!(read.valid_split(), Some(state(0, 2, 420)));
}

#[test]
fn no_split_is_not_written_and_old_files_have_none() {
    let bytes = SessionStore::encode(&session(None));
    let text = String::from_utf8(bytes).unwrap();
    assert!(!text.contains("split"));
    let read: Session = serde_json::from_str(&text).unwrap();
    assert_eq!(read.valid_split(), None);
}

#[test]
fn a_missing_ratio_means_even_halves() {
    let read: SplitState = serde_json::from_str(r#"{ "left": 1, "right": 0 }"#).unwrap();
    assert_eq!(read, state(1, 0, 500));
}

#[test]
fn impossible_positions_mean_no_split() {
    for (left, right) in [(2, 2), (0, 3), (3, 2), (0, 1)] {
        assert_eq!(session(Some(state(left, right, 500))).valid_split(), None);
    }
    let mut unknown = session(Some(state(0, 2, 500)));
    unknown.active = None;
    assert_eq!(unknown.valid_split(), None);
}

#[test]
fn extreme_ratios_are_clamped() {
    for (ratio, expected) in [(0, 50), (1000, 950), (u16::MAX, 950), (333, 333)] {
        let split = session(Some(state(0, 2, ratio))).valid_split().unwrap();
        assert_eq!(split.ratio, expected);
    }
}
