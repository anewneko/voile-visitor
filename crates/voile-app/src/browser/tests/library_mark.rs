use std::fs;
use std::path::Path;

use iced::widget::Id;
use iced::{Event, Point, Rectangle, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;
use voile_core::library::{Access, LibraryId};

use super::harness::{Files, Harness};
use super::icons::click_at;
use super::search::{settings, with_libraries};
use super::tree_menu::refresh;
use crate::browser::dialog::Dialog;
use crate::browser::library::{ACCESS_MARK, LibraryMessage, MARK_HEIGHT, Status};
use crate::browser::sidebar::{SIDEBAR_WIDTH, SidebarMessage};
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 700.0);
const LONG: &str = "很長很長的書庫名稱用來確認標籤不會被擠到看不見的地方還要再長一點點";

type Marks = Vec<Rectangle>;

fn shelves(names: &[&str]) -> (Files, Harness, Vec<LibraryId>) {
    let files = Files::new();
    for name in names {
        files.write(&format!("{name}/a.md"), "# 甲\n");
    }
    let mut harness = with_libraries(&files, &[], names);
    refresh(&mut harness);
    let ids = harness
        .browser
        .libraries
        .entries()
        .iter()
        .map(|entry| entry.id().clone())
        .collect();
    (files, harness, ids)
}

fn set(harness: &mut Harness, id: &LibraryId, access: Access) {
    let message = LibraryMessage::SetAccess(id.clone(), access);
    harness.send(Message::Library(message));
}

fn marks(browser: &Browser) -> (Marks, Marks) {
    let id = Id::new(ACCESS_MARK);
    let mut found = Vec::new();
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if candidate.id() == Some(&id) {
            found.push(candidate.bounds());
        }
        None
    });
    let tree = if browser.is_showing(&Dialog::Library) {
        found.len() / 2
    } else {
        found.len()
    };
    let dialog = found.split_off(tree);
    (found, dialog)
}

fn names(browser: &Browser, name: &str) -> Vec<Rectangle> {
    let mut found = Vec::new();
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if let Candidate::Text {
            content, bounds, ..
        } = candidate
            && content == name
        {
            found.push(bounds);
        }
        None
    });
    found
}

#[test]
fn the_tree_and_the_dialog_mark_libraries_ai_can_reach() {
    let (_files, mut harness, ids) = shelves(&["筆記", "專案文件", "日記"]);
    set(&mut harness, &ids[1], Access::ReadOnly);
    set(&mut harness, &ids[2], Access::Hidden);
    let (tree, dialog) = marks(&harness.browser);
    assert_eq!(tree.len(), 2);
    assert!(tree.iter().all(|place| place.x < SIDEBAR_WIDTH), "{tree:?}");
    assert!(dialog.is_empty(), "{dialog:?}");
    harness.send(Message::Library(LibraryMessage::Open));
    let (tree, dialog) = marks(&harness.browser);
    assert_eq!((tree.len(), dialog.len()), (2, 2));
    for (index, name) in ["筆記", "專案文件"].into_iter().enumerate() {
        let named = names(&harness.browser, name);
        for place in [tree[index], dialog[index]] {
            assert_eq!(place.size(), tree[0].size());
            let beside = |name: &Rectangle| {
                place.x > name.x + name.width && (place.center_y() - name.center_y()).abs() <= 1.0
            };
            assert!(named.iter().any(beside), "{place:?} {named:?}");
        }
    }
}

#[test]
fn changing_the_access_updates_both_marks_at_once() {
    let (_files, mut harness, ids) = shelves(&["筆記"]);
    harness.send(Message::Library(LibraryMessage::Open));
    for (access, shown) in [
        (Access::ReadOnly, 1),
        (Access::Hidden, 0),
        (Access::Editable, 1),
    ] {
        set(&mut harness, &ids[0], access);
        let (tree, dialog) = marks(&harness.browser);
        assert_eq!((tree.len(), dialog.len()), (shown, shown));
    }
}

#[test]
fn a_long_library_name_gives_way_to_the_mark() {
    let (files, mut harness, _) = shelves(&[LONG]);
    let (_short_files, short, _) = shelves(&["筆記"]);
    let full = marks(&short.browser).0[0].size();
    assert!((full.height - MARK_HEIGHT).abs() < f32::EPSILON, "{full:?}");
    let inside = |marks: &Marks, right: f32| {
        let place = marks[0];
        assert_eq!(place.size(), full);
        assert!(place.x + place.width <= right, "{place:?}");
        place.x
    };
    let (tree, _) = marks(&harness.browser);
    let resting = inside(&tree, SIDEBAR_WIDTH);
    let hover = SidebarMessage::Hover(files.path(LONG), true);
    harness.send(Message::Sidebar(hover));
    let (hovered, _) = marks(&harness.browser);
    assert!(inside(&hovered, SIDEBAR_WIDTH) < resting);
    harness.send(Message::Library(LibraryMessage::Open));
    let (_, dialog) = marks(&harness.browser);
    inside(&dialog, WINDOW.0);
}

#[test]
fn pressing_the_mark_is_pressing_the_row() {
    let (files, harness, _) = shelves(&["筆記"]);
    let (tree, _) = marks(&harness.browser);
    let shelf = Message::Sidebar(SidebarMessage::Shelf(files.path("筆記")));
    let messages = click_at(&harness.browser, tree[0].center());
    assert!(messages.contains(&shelf), "{messages:?}");
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app library_mark_snapshots -- --ignored --nocapture"]
fn library_mark_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpbb-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let (_files, mut harness, ids) = shelves(&["筆記", "專案文件", "日記", LONG]);
    for (id, access) in ids.iter().zip([
        Access::Editable,
        Access::ReadOnly,
        Access::Hidden,
        Access::Editable,
    ]) {
        let ready = Status::Ready {
            count: 128,
            archived: 3,
            rebuilt: false,
        };
        harness.send(Message::Library(LibraryMessage::Worker(id.clone(), ready)));
        set(&mut harness, id, access);
    }
    harness.browser.status = None;
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let theme = if dark { "dark" } else { "light" };
        let file = |name: &str| dir.join(format!("{name}-{theme}.png"));
        snap(&harness.browser, None, &file("tree"));
        for (number, place) in marks(&harness.browser).0.iter().take(2).enumerate() {
            let at = Some(place.center());
            snap(&harness.browser, at, &file(&format!("tree-hint{number}")));
        }
        harness.send(Message::Library(LibraryMessage::Open));
        snap(&harness.browser, None, &file("library"));
        for (number, place) in marks(&harness.browser).1.iter().take(2).enumerate() {
            let at = Some(place.center());
            snap(
                &harness.browser,
                at,
                &file(&format!("library-hint{number}")),
            );
        }
        harness.send(Message::CloseDialog);
    }
    eprintln!("截圖：{}", dir.display());
}

fn snap(browser: &Browser, pointer: Option<Point>, file: &Path) {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    if let Some(at) = pointer {
        ui.point_at(at);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
    }
    let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
    assert!(snapshot.matches_image(file).expect("可寫入"));
}
