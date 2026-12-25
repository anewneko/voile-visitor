use std::fs;

use super::harness::{Files, Harness};
use super::language_screens::{assert_translated, snap};
use super::language_visits::Visitor;
use super::language_visits_conflict::{visit_comparing, visit_pictures, visit_questions};
use super::language_visits_organize::{
    visit_merging, visit_moving_blocks, visit_refusals, visit_splitting,
};

const SHOTS: [&str; 31] = [
    "question-close",
    "question-changed",
    "question-gone",
    "question-draft",
    "question-move-two",
    "compare",
    "compare-chosen",
    "compare-applied",
    "compare-identical",
    "compare-draft",
    "pictures-one",
    "pictures-waiting",
    "pictures-sides",
    "pictures-states",
    "organize-selection-menu",
    "organize-block-menu",
    "organize-more-menu",
    "organize-move",
    "organize-move-new",
    "organize-move-target",
    "organize-move-confirm",
    "organize-move-done",
    "organize-split",
    "organize-split-confirm",
    "organize-failed",
    "organize-merge",
    "organize-merge-warnings",
    "organize-merge-one",
    "organize-merge-many",
    "refused-outside",
    "refused-source",
];

#[test]
fn question_cards_are_fully_translated() {
    assert_translated(visit_questions);
}

#[test]
fn comparison_screens_are_fully_translated() {
    assert_translated(visit_comparing);
}

#[test]
fn picture_screens_are_fully_translated() {
    assert_translated(visit_pictures);
}

#[test]
fn block_moving_screens_are_fully_translated() {
    assert_translated(visit_moving_blocks);
}

#[test]
fn splitting_screens_are_fully_translated() {
    assert_translated(visit_splitting);
}

#[test]
fn merging_screens_are_fully_translated() {
    assert_translated(visit_merging);
}

#[test]
fn refusals_to_organize_are_fully_translated() {
    assert_translated(visit_refusals);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app language_organize_snapshots -- --ignored --nocapture"]
fn language_organize_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpas-organize-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let walks: [fn(&Files, Visitor<'_>); 7] = [
        visit_questions,
        visit_comparing,
        visit_pictures,
        visit_moving_blocks,
        visit_splitting,
        visit_merging,
        visit_refusals,
    ];
    for (folder, size) in [("wide", (1000.0, 700.0)), ("narrow", (640.0, 560.0))] {
        let dir = dir.join(folder);
        let mut visit = |harness: &mut Harness, name: &str| {
            if SHOTS.contains(&name) {
                snap(harness, &dir, name, size);
            }
        };
        for walk in walks {
            walk(&Files::new(), &mut visit);
        }
    }
    eprintln!("截圖在 {}", dir.display());
}
