use std::fs;
use std::path::Path;

use iced::Settings;
use iced_test::simulator::Simulator;
use voile_core::library::{Access, LibraryEntry, Registry};

use super::harness::{Files, Harness};
use crate::browser::library::{Libraries, LibraryMessage, Status};
use crate::browser::{Browser, Message};
use crate::render::DEFAULT_FONT;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

fn with_libraries(files: &Files, names: &[&str]) -> (Harness, Vec<LibraryEntry>) {
    let mut registry = Registry::load(&files.path("config")).unwrap();
    let mut entries = Vec::new();
    for name in names {
        files.write(&format!("{name}/a.md"), "# 甲\n");
        entries.push(registry.add(&files.path(name)).unwrap());
    }
    let mut harness = Harness::new(&[]);
    harness.browser.libraries = Libraries::new(registry);
    (harness, entries)
}

fn stored(files: &Files, entry: &LibraryEntry) -> Access {
    Registry::load(&files.path("config")).unwrap().access(entry)
}

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui.click(label).expect("找得到選項");
    ui.into_messages().collect()
}

#[test]
fn picking_an_option_saves_it_at_once_without_rescanning() {
    let files = Files::new();
    let (mut harness, entries) = with_libraries(&files, &["books"]);
    let books = &entries[0];
    harness.send(library(LibraryMessage::Open));
    let jobs = harness.browser.libraries.jobs();
    for (label, access) in [
        ("唯讀", Access::ReadOnly),
        ("隱藏", Access::Hidden),
        ("可編輯", Access::Editable),
    ] {
        let message = library(LibraryMessage::SetAccess(books.id().clone(), access));
        assert!(clicked(&harness.browser, label).contains(&message));
        harness.send(message);
        assert_eq!(harness.browser.libraries.access(books), access);
        assert_eq!(stored(&files, books), access);
        assert!(harness.status().contains(label), "{}", harness.status());
    }
    assert_eq!(harness.browser.libraries.jobs(), jobs);
}

#[test]
fn each_library_keeps_its_own_access_and_the_app_ignores_it() {
    let files = Files::new();
    let (mut harness, entries) = with_libraries(&files, &["books", "notes"]);
    let hidden = LibraryMessage::SetAccess(entries[0].id().clone(), Access::Hidden);
    harness.send(library(hidden));
    let libraries = &harness.browser.libraries;
    assert_eq!(libraries.access(&entries[0]), Access::Hidden);
    assert_eq!(libraries.access(&entries[1]), Access::Editable);
    assert_eq!(libraries.entries(), entries);
    assert_eq!(libraries.jobs().len(), 2);
}

#[test]
fn a_failed_change_is_explained_and_not_shown_as_done() {
    let files = Files::new();
    let (mut harness, entries) = with_libraries(&files, &["books"]);
    files.write("config/libraries.json", "{ 壞掉");
    let hidden = LibraryMessage::SetAccess(entries[0].id().clone(), Access::Hidden);
    harness.send(library(hidden));
    let libraries = &harness.browser.libraries;
    assert_eq!(libraries.access(&entries[0]), Access::Editable);
    assert!(
        libraries
            .problem()
            .unwrap()
            .to_string()
            .contains("維持原本的設定")
    );
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app library_access_snapshots -- --ignored --nocapture"]
fn library_access_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpau-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    let (mut harness, entries) = with_libraries(&files, &["筆記", "專案文件", "日記"]);
    for (entry, access) in entries
        .iter()
        .zip([Access::Editable, Access::ReadOnly, Access::Hidden])
    {
        let ready = Status::Ready {
            count: 128,
            archived: 3,
            rebuilt: false,
        };
        harness.send(library(LibraryMessage::Worker(entry.id().clone(), ready)));
        harness.send(library(LibraryMessage::SetAccess(
            entry.id().clone(),
            access,
        )));
    }
    harness.send(library(LibraryMessage::Open));
    harness.browser.status = None;
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let theme = if dark { "dark" } else { "light" };
        snap(&harness.browser, &dir.join(format!("library-{theme}.png")));
    }
    eprintln!("截圖：{}", dir.display());
}

fn snap(browser: &Browser, file: &Path) {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
    assert!(snapshot.matches_image(file).expect("可寫入"));
}
