use std::fs;

use super::harness::{Files, Harness};
use super::language_screens::{assert_translated, snap};
use super::language_visits::Visitor;
use super::language_visits_window::{visit_menus, visit_pages, visit_settings};

#[test]
fn pages_are_fully_translated() {
    assert_translated(visit_pages);
}

#[test]
fn settings_are_fully_translated() {
    assert_translated(visit_settings);
}

#[test]
fn menus_are_fully_translated() {
    assert_translated(visit_menus);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app language_window_snapshots -- --ignored --nocapture"]
fn language_window_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpas-window-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let walks: [fn(&Files, Visitor<'_>); 3] = [visit_pages, visit_settings, visit_menus];
    for (folder, size) in [("wide", (1000.0, 700.0)), ("narrow", (640.0, 560.0))] {
        let dir = dir.join(folder);
        for walk in walks {
            walk(&Files::new(), &mut |harness: &mut Harness, name| {
                snap(harness, &dir, name, size);
            });
        }
    }
    eprintln!("截圖在 {}", dir.display());
}
