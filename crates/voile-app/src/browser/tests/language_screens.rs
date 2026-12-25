use std::fs;
use std::path::Path;

use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;
use voile_core::language::{Language, LanguageChoice};

use super::harness::{Files, Harness};
use super::language::texts;
use super::language_visits::{
    Visitor, visit_bookmarks, visit_libraries, visit_outline, visit_search,
};
use super::language_visits_batch::{visit_batch, visit_replacing, visit_saving};
use super::language_visits_files::{
    visit_address, visit_creating, visit_deleting, visit_renaming, visit_sides, visit_tags,
};
use super::language_visits_links::{
    visit_backlinks, visit_broken, visit_moving, visit_repair, visit_repair_headings,
};
use super::search::settings;
use crate::browser::settings::SettingsMessage;
use crate::browser::{JAPANESE_NAME, Message};
use crate::i18n::is_chinese;
use crate::i18n::tagging::Bar;
use crate::render;

const SAME_IN_JAPANESE: [&str; 7] = [
    "設定",
    "展開",
    "準備中…",
    "ドキュメント",
    "修復…",
    "移動",
    "位置",
];
const INDENT: char = '\u{3000}';
const NOT_TRANSLATED_YET: [&str; 6] = [
    "隱藏",
    "唯讀",
    "可編輯",
    "書庫索引 ",
    "有未存的變更或草稿，請先儲存或捨棄",
    "檔案在這之前被其他程式修改過",
];

const SHOTS: [&str; 85] = [
    "library-empty",
    "library-unavailable",
    "library-ready",
    "library-remove",
    "library-added",
    "tree",
    "tree-library-menu",
    "tree-folder-menu",
    "tree-blank-menu",
    "outline-all-false",
    "outline-found-true",
    "outline-nothing-false",
    "bookmarks-empty",
    "bookmarks-damaged",
    "bookmarks-all",
    "bookmarks-nothing",
    "visits-empty",
    "visits-all",
    "visits-clear",
    "search-help",
    "search-found",
    "search-failed",
    "library-tags",
    "address-files",
    "address-sections",
    "address-no-files",
    "address-no-document",
    "address-missing",
    "create-file",
    "create-folder",
    "create-locked",
    "rename-file",
    "rename-folder",
    "rename-confirm",
    "rename-running",
    "delete-file",
    "delete-folder",
    "delete-planning",
    "delete-incomplete",
    "delete-done",
    "tags-bar",
    "tags-tip",
    "tags-empty",
    "tags-picker",
    "tags-typed",
    "tags-archived",
    "tags-unsaved",
    "sides-find",
    "sides-nothing",
    "sides-blank",
    "sides-locked",
    "sides-held",
    "backlinks",
    "backlinks-none",
    "broken-pending",
    "broken-list",
    "broken-none",
    "repair-documents",
    "repair-create",
    "repair-confirm",
    "repair-done",
    "repair-unwritable",
    "repair-headings",
    "repair-no-headings",
    "repair-no-documents",
    "repair-create-folders",
    "moving-skipped",
    "moving-outside",
    "batch-selected",
    "batch-add",
    "batch-remove",
    "batch-add-confirm",
    "batch-remove-done",
    "replace-empty",
    "replace-deleted",
    "replace-nothing",
    "replace-preview",
    "replace-confirm",
    "replace-done",
    "batch-outside",
    "close-tabs",
    "draft-clashing",
    "draft-exit",
    "save-draft-exposed",
    "outside-draft",
];

fn choose(harness: &mut Harness, language: Language) {
    let choice = LanguageChoice::Fixed(language);
    harness.send(Message::Settings(SettingsMessage::Language(choice)));
}

fn is_ideograph(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}')
}

fn untranslated(harness: &mut Harness) -> Vec<String> {
    let mut shown = |language| {
        choose(harness, language);
        texts(harness.browser.view())
    };
    let chinese = shown(Language::TraditionalChinese);
    let english = shown(Language::English);
    let japanese = shown(Language::Japanese)
        .into_iter()
        .filter(|text| chinese.contains(text) && text.contains(is_ideograph))
        .filter(|text| !SAME_IN_JAPANESE.contains(&text.as_str()) && !text.contains(" 年前"));
    let left = english
        .into_iter()
        .chain(japanese)
        .filter(|text| {
            text.trim_start_matches(INDENT).contains(is_chinese) && text != JAPANESE_NAME
        })
        .filter(|text| !NOT_TRANSLATED_YET.iter().any(|label| text.contains(label)))
        .collect();
    choose(harness, Language::TraditionalChinese);
    left
}

pub(super) fn assert_translated(walk: impl FnOnce(&Files, Visitor<'_>)) {
    let mut problems = Vec::new();
    walk(&Files::new(), &mut |harness, name| {
        let left = untranslated(harness);
        if !left.is_empty() {
            problems.push((name.to_owned(), left));
        }
    });
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn library_screens_are_fully_translated() {
    assert_translated(visit_libraries);
}

#[test]
fn outline_screens_are_fully_translated() {
    assert_translated(visit_outline);
}

#[test]
fn bookmark_screens_are_fully_translated() {
    assert_translated(visit_bookmarks);
}

#[test]
fn search_screens_are_fully_translated() {
    assert_translated(visit_search);
}

#[test]
fn address_screens_are_fully_translated() {
    assert_translated(visit_address);
}

#[test]
fn creating_screens_are_fully_translated() {
    assert_translated(visit_creating);
}

#[test]
fn renaming_screens_are_fully_translated() {
    assert_translated(visit_renaming);
}

#[test]
fn deleting_screens_are_fully_translated() {
    assert_translated(visit_deleting);
}

#[test]
fn tag_screens_are_fully_translated() {
    assert_translated(visit_tags);
}

#[test]
fn side_by_side_screens_are_fully_translated() {
    assert_translated(visit_sides);
}

#[test]
fn backlink_screens_are_fully_translated() {
    assert_translated(visit_backlinks);
}

#[test]
fn broken_link_screens_are_fully_translated() {
    assert_translated(visit_broken);
}

#[test]
fn repair_screens_are_fully_translated() {
    assert_translated(visit_repair);
}

#[test]
fn heading_repair_screens_are_fully_translated() {
    assert_translated(visit_repair_headings);
}

#[test]
fn moving_screens_are_fully_translated() {
    assert_translated(visit_moving);
}

#[test]
fn batch_screens_are_fully_translated() {
    assert_translated(visit_batch);
}

#[test]
fn replacing_screens_are_fully_translated() {
    assert_translated(visit_replacing);
}

#[test]
fn saving_screens_are_fully_translated() {
    assert_translated(visit_saving);
}

pub(super) fn snap(harness: &mut Harness, dir: &Path, name: &str, size: (f32, f32)) {
    for language in [Language::English, Language::Japanese] {
        choose(harness, language);
        for dark in [false, true] {
            if harness.browser.dark != dark {
                harness.send(Message::ToggleTheme);
            }
            let settings = iced::Settings {
                default_font: render::ui_font(),
                ..settings()
            };
            let mut ui = Simulator::with_size(settings, size, harness.browser.view());
            let position = if name == "tags-tip" {
                let archive = ui.find(Bar::Archive.to_string()).expect("有歸檔按鈕");
                archive.bounds().center()
            } else {
                Point::ORIGIN
            };
            ui.point_at(position);
            let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position })]);
            let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
            let theme = if dark { "dark" } else { "light" };
            let file = format!("{name}-{}-{theme}.png", language.code());
            assert!(snapshot.matches_image(dir.join(file)).expect("可寫入"));
        }
    }
    choose(harness, Language::TraditionalChinese);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app language_snapshots -- --ignored --nocapture"]
fn language_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpas-snapshots");
    let _ = fs::remove_dir_all(&dir);
    for (folder, size) in [("wide", (1000.0, 700.0)), ("narrow", (640.0, 560.0))] {
        let dir = dir.join(folder);
        let mut visit = |harness: &mut Harness, name: &str| {
            if SHOTS.contains(&name) {
                snap(harness, &dir, name, size);
            }
        };
        visit_libraries(&Files::new(), &mut visit);
        visit_outline(&Files::new(), &mut visit);
        visit_bookmarks(&Files::new(), &mut visit);
        visit_search(&Files::new(), &mut visit);
        visit_address(&Files::new(), &mut visit);
        visit_creating(&Files::new(), &mut visit);
        visit_renaming(&Files::new(), &mut visit);
        visit_deleting(&Files::new(), &mut visit);
        visit_tags(&Files::new(), &mut visit);
        visit_sides(&Files::new(), &mut visit);
        visit_backlinks(&Files::new(), &mut visit);
        visit_broken(&Files::new(), &mut visit);
        visit_repair(&Files::new(), &mut visit);
        visit_repair_headings(&Files::new(), &mut visit);
        visit_moving(&Files::new(), &mut visit);
        visit_batch(&Files::new(), &mut visit);
        visit_replacing(&Files::new(), &mut visit);
        visit_saving(&Files::new(), &mut visit);
    }
    eprintln!("截圖在 {}", dir.display());
}
