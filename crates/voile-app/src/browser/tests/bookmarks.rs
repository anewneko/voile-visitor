use std::path::{Path, PathBuf};

use iced::keyboard::{Key, Modifiers};
use iced_test::simulator::Simulator;
use voile_core::bookmarks::BookmarkStore;

use super::harness::{Files, Harness, long_document};
use super::icons::icons;
use super::search::settings;
use crate::browser::bookmarks::{BookmarkMessage, Bookmarks, Pane, ago};
use crate::browser::dialog::Dialog;
use crate::browser::input::shortcut;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::{Browser, Message};
use crate::theme::Icon;

fn send(harness: &mut Harness, message: BookmarkMessage) {
    harness.send(Message::Bookmarks(message));
}

fn guide(files: &Files) -> PathBuf {
    files.write("guide.md", &long_document("指南", &["安裝", "設定"]))
}

fn anchor_of(harness: &Harness, path: &Path) -> Option<String> {
    let bookmark = harness.browser.bookmarks.list.get(path).expect("應有書籤");
    bookmark.anchor.clone()
}

fn visited(harness: &Harness) -> Vec<PathBuf> {
    harness
        .browser
        .bookmarks
        .visits
        .entries()
        .iter()
        .map(|visit| visit.path.clone())
        .collect()
}

fn pick(harness: &mut Harness, pane: Pane, path: &Path) {
    send(
        harness,
        BookmarkMessage::Pick {
            pane,
            path: path.to_path_buf(),
            background: false,
        },
    );
}

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), browser.view());
    ui.find(label).is_ok()
}

#[test]
fn ctrl_d_toggles_ctrl_h_and_ctrl_shift_o_open_the_lists() {
    let press = |c: char, modifiers: Modifiers| {
        shortcut(&Key::Character(c.to_string().into()), Some(c), modifiers)
    };
    let ctrl = |c: char| press(c, Modifiers::CTRL);
    let shifted = |c: char| press(c, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(ctrl('d'), Some(Message::Bookmarks(BookmarkMessage::Toggle)));
    assert_eq!(
        ctrl('h'),
        Some(Message::Bookmarks(BookmarkMessage::Open(Pane::Visits)))
    );
    for key in ['o', 'O'] {
        assert_eq!(
            shifted(key),
            Some(Message::Bookmarks(BookmarkMessage::Open(Pane::Bookmarks)))
        );
    }
    assert_eq!(ctrl('o'), Some(Message::OpenDialog));
}

#[test]
fn the_star_bookmarks_the_section_at_the_top_and_removes_it_again() {
    let files = Files::new();
    let path = guide(&files);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    assert_eq!(icons(&harness.browser, Icon::Bookmark).len(), 1);
    let heading = harness.heading_block("設定");
    harness.scroll_to(heading + 1);
    send(&mut harness, BookmarkMessage::Toggle);
    assert_eq!(anchor_of(&harness, &path), Some("設定".to_owned()));
    assert!(
        harness.status().contains("指南 › 設定"),
        "{}",
        harness.status()
    );
    assert_eq!(icons(&harness.browser, Icon::BookmarkFilled).len(), 1);
    send(&mut harness, BookmarkMessage::Toggle);
    assert!(!harness.browser.bookmarks.list.contains(&path));
    assert_eq!(icons(&harness.browser, Icon::Bookmark).len(), 1);
}

#[test]
fn a_bookmark_at_the_top_points_at_the_whole_document() {
    let files = Files::new();
    let path = guide(&files);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    send(&mut harness, BookmarkMessage::Toggle);
    assert_eq!(anchor_of(&harness, &path), None);
}

#[test]
fn bookmarks_open_at_their_section_in_the_current_tab_and_close_the_dialog() {
    let files = Files::new();
    let path = guide(&files);
    let other = files.write("other.md", "# 其他\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.scroll_to(harness.heading_block("安裝"));
    send(&mut harness, BookmarkMessage::Toggle);
    harness.send(Message::CloseActiveTab);
    harness.send(Message::FilesChosen(vec![other.clone()]));
    send(&mut harness, BookmarkMessage::Open(Pane::Bookmarks));
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert_eq!(harness.active().title(), "other.md");
    assert!(shows(&harness.browser, "書籤"));
    assert!(shows(&harness.browser, "指南"));
    pick(&mut harness, Pane::Bookmarks, &path);
    assert_eq!(harness.browser.dialog, None);
    assert_eq!(harness.active_path(), path);
    assert_eq!(harness.top_block().0, harness.heading_block("安裝"));
    assert_eq!(harness.tab_paths(), std::slice::from_ref(&path));
    assert!(harness.active().history.can_go_back());
}

#[test]
fn picking_a_bookmark_of_an_open_document_jumps_to_its_section() {
    let files = Files::new();
    let path = guide(&files);
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.scroll_to(harness.heading_block("設定"));
    send(&mut harness, BookmarkMessage::Toggle);
    harness.scroll_to(0);
    send(&mut harness, BookmarkMessage::Open(Pane::Bookmarks));
    pick(&mut harness, Pane::Bookmarks, &path);
    assert_eq!(harness.tab_paths().len(), 1);
    assert_eq!(harness.active_path(), path);
    assert_eq!(harness.top_block().0, harness.heading_block("設定"));
}

#[test]
fn reading_history_lists_documents_newest_first_and_can_be_cleared() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n\n[乙](b.md)\n");
    let b = files.write("b.md", "# 乙\n\n[甲](a.md)\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::ModifiersChanged(Modifiers::default()));
    assert_eq!(visited(&harness), std::slice::from_ref(&a));
    harness.send(Message::Page(crate::render::Message::LinkClicked(
        "b.md".to_owned(),
    )));
    assert_eq!(visited(&harness), [b.clone(), a.clone()]);
    harness.send(Message::Back);
    assert_eq!(visited(&harness), [a.clone(), b.clone()]);
    send(&mut harness, BookmarkMessage::Open(Pane::Visits));
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert!(shows(&harness.browser, "乙"));
    pick(&mut harness, Pane::Visits, &b);
    assert_eq!(harness.active_path(), b);
    assert_eq!(visited(&harness), [b.clone(), a.clone()]);
    send(&mut harness, BookmarkMessage::Open(Pane::Visits));
    send(&mut harness, BookmarkMessage::Clear);
    assert_eq!(visited(&harness).len(), 2);
    send(&mut harness, BookmarkMessage::ConfirmClear(true));
    assert_eq!(visited(&harness), Vec::<PathBuf>::new());
}

#[test]
fn the_filter_narrows_both_lists() {
    let files = Files::new();
    let a = files.write("notes/a.md", "# 讀書筆記\n");
    let b = files.write("b.md", "# 旅行\n");
    let mut harness = Harness::new(&[a, b]);
    harness.send(Message::CycleTab { forward: true });
    send(&mut harness, BookmarkMessage::Open(Pane::Visits));
    assert!(shows(&harness.browser, "讀書筆記"));
    send(&mut harness, BookmarkMessage::Filter("旅".to_owned()));
    assert!(!shows(&harness.browser, "讀書筆記"));
    assert!(shows(&harness.browser, "旅行"));
}

#[test]
fn missing_documents_are_marked_and_can_be_removed_without_opening() {
    let files = Files::new();
    let path = files.write("gone.md", "# 會消失\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    send(&mut harness, BookmarkMessage::Toggle);
    harness.send(Message::CloseActiveTab);
    std::fs::remove_file(&path).unwrap();
    send(&mut harness, BookmarkMessage::Open(Pane::Bookmarks));
    assert!(harness.browser.bookmarks.missing.contains(&path));
    assert!(shows(&harness.browser, "移除失效的書籤（1 個）"));
    pick(&mut harness, Pane::Bookmarks, &path);
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert!(
        harness.status().starts_with("找不到這份文件"),
        "{}",
        harness.status()
    );
    send(
        &mut harness,
        BookmarkMessage::RemoveMissing(Pane::Bookmarks),
    );
    assert!(harness.browser.bookmarks.list.is_empty());
    send(&mut harness, BookmarkMessage::Show(Pane::Visits));
    send(
        &mut harness,
        BookmarkMessage::Remove {
            pane: Pane::Visits,
            path: path.clone(),
        },
    );
    assert_eq!(visited(&harness), Vec::<PathBuf>::new());
}

#[test]
fn bookmarks_and_visits_are_written_and_read_back() {
    let files = Files::new();
    let path = guide(&files);
    let dir = files.path("config");
    let mut first = Harness::new(std::slice::from_ref(&path));
    first.browser.bookmarks = Bookmarks::open(BookmarkStore::new(dir.clone()));
    first.scroll_to(first.heading_block("安裝"));
    send(&mut first, BookmarkMessage::Toggle);
    let reopened = Bookmarks::open(BookmarkStore::new(dir));
    assert_eq!(reopened.list.entries()[0].anchor.as_deref(), Some("安裝"));
    assert_eq!(reopened.visits.entries()[0].path, path);
    assert_eq!(reopened.problem(), None);
}

#[test]
fn a_corrupt_bookmark_file_is_set_aside() {
    let files = Files::new();
    let bad = files.write("config/bookmarks.json", "{ 壞掉");
    let bookmarks = Bookmarks::open(BookmarkStore::new(files.path("config")));
    assert!(bookmarks.list.is_empty());
    let problem = bookmarks.problem().unwrap().to_string();
    assert!(problem.contains("bookmarks.json.bad"), "{problem}");
    assert!(!bad.exists());
}

#[test]
fn the_bookmark_dialog_is_not_restored_after_a_restart() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let mut first = Harness::with_stores(std::slice::from_ref(&path), &drafts, Some(&session));
    send(&mut first, BookmarkMessage::Open(Pane::Visits));
    first.send(Message::CloseRequested);
    drop(first);
    let second = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(second.browser.tabs.len(), 1);
    assert_eq!(second.browser.dialog, None);
    assert_eq!(second.active_path(), path);
}

#[test]
fn ctrl_click_keeps_the_dialog_open_and_ctrl_h_toggles_the_history() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let b = files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    let visits = || {
        Message::Shortcut(Box::new(Message::Bookmarks(BookmarkMessage::Open(
            Pane::Visits,
        ))))
    };
    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    harness.send(visits());
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert!(shows(&harness.browser, "閱讀紀錄"));
    send(
        &mut harness,
        BookmarkMessage::Pick {
            pane: Pane::Visits,
            path: b.clone(),
            background: true,
        },
    );
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert_eq!(harness.tab_paths(), [a.clone(), b]);
    assert_eq!(harness.active_path(), a);
    harness.send(visits());
    assert_eq!(harness.browser.dialog, None);
    send(&mut harness, BookmarkMessage::Open(Pane::Bookmarks));
    harness.send(visits());
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert_eq!(harness.browser.bookmarks.pane, Pane::Visits);
    let bookmarks = || {
        Message::Shortcut(Box::new(Message::Bookmarks(BookmarkMessage::Open(
            Pane::Bookmarks,
        ))))
    };
    harness.send(bookmarks());
    assert_eq!(harness.browser.dialog, Some(Dialog::Bookmarks));
    assert_eq!(harness.browser.bookmarks.pane, Pane::Bookmarks);
    harness.send(bookmarks());
    assert_eq!(harness.browser.dialog, None);
}

#[test]
fn times_are_shown_relative_to_now() {
    let now = 100_000_000;
    assert_eq!(ago(now - 5, now), "剛剛");
    assert_eq!(ago(now + 5, now), "剛剛");
    assert_eq!(ago(now - 125, now), "2 分鐘前");
    assert_eq!(ago(now - 3 * 3600, now), "3 小時前");
    assert_eq!(ago(now - 26 * 3600, now), "1 天前");
    assert_eq!(ago(now - 45 * 86_400, now), "1 個月前");
    assert_eq!(ago(now - 800 * 86_400, now), "2 年前");
}

#[test]
fn picking_from_a_new_tab_fills_that_tab() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n\n[乙](b.md)\n");
    let b = files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::Page(crate::render::Message::LinkClicked(
        "b.md".to_owned(),
    )));
    harness.send(Message::Back);
    harness.send(Message::NewTab);
    assert_eq!(harness.browser.tabs.len(), 2);
    send(&mut harness, BookmarkMessage::Open(Pane::Visits));
    pick(&mut harness, Pane::Visits, &b);
    assert_eq!(harness.browser.dialog, None);
    assert_eq!(harness.tab_paths(), [a, b.clone()]);
    assert_eq!(harness.active_path(), b);
}
