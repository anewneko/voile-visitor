use super::harness::{Files, Harness};
use super::language_window::{assert_status_translated, assert_window_translated};
use super::links::in_library;
use super::marking::select_blocks;
use super::repair::right_click_link;
use super::search::with_libraries;
use super::source_menu::{Kind, right_click};
use crate::browser::Message;
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::menu::MenuMessage;
use crate::browser::mode::Mode;
use crate::browser::split::SplitMessage;
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::browser::zoom::ZoomMessage;
use crate::render;

#[test]
fn menus_change_language_when_their_actions_are_reversed() {
    let files = Files::new();
    let paths = ["a.md", "b.md"].map(|name| files.write(name, "# One\n"));
    let mut harness = Harness::new(&paths);
    let id = harness.active().id;
    let menu = |message| Message::TabMenu(message);
    harness.send(menu(TabMenuMessage::Pick(id, TabAction::ToggleBookmark)));
    harness.send(Message::SetMode(Mode::Locked));
    harness.send(Message::Split(SplitMessage::Toggle));
    harness.send(Message::Menu(MenuMessage::Open));
    assert_window_translated(&harness, &["結束左右對照"]);
    harness.send(Message::Menu(MenuMessage::Close));
    harness.send(menu(TabMenuMessage::Open(id)));
    assert_window_translated(&harness, &["解除鎖定"]);
}

#[test]
fn text_menus_change_language_on_marked_text_and_broken_links() {
    let files = Files::new();
    let path = files.write("a.md", "**one**\n\n*two*\n\n>!six!<\n");
    let mut harness = Harness::new(&[path]);
    for (block, label) in [(0, "取消粗體"), (1, "取消斜體"), (2, "取消防窺")] {
        select_blocks(&mut harness, (block, 0), (block, 3));
        right_click(&mut harness, Kind::Block(block));
        assert_window_translated(&harness, &[label]);
        harness.send(Message::Escape);
    }
    let broken = files.write("books/c.md", "[gone](none.md)\n");
    let mut harness = in_library(&files, &[broken]);
    right_click_link(&mut harness, 0);
    assert_window_translated(&harness, &["修復連結…"]);
}

#[test]
fn unsaved_drafts_and_unusual_pages_change_language() {
    let files = Files::new();
    files.write("other.txt", "x\n");
    let path = files.write("a.md", "# One\n\n[x](other.txt)\n");
    let drafts = files.path("drafts");
    let mut first = Harness::with_drafts(std::slice::from_ref(&path), &drafts);
    first.type_at_start(0, "mine ");
    first.send(Message::CloseRequested);
    drop(first);
    let mut harness = Harness::with_drafts(&[], &drafts);
    assert_window_translated(
        &harness,
        &["未存的草稿", "這些檔案有上次未存的變更，點一下開啟並還原。"],
    );
    harness.send(Message::FilesChosen(vec![path.clone()]));
    assert_status_translated(&harness, "已還原上次未存的變更");
    harness.send(Message::Save);
    let link = render::Message::LinkClicked("other.txt".to_owned());
    harness.send(Message::Page(link));
    assert_window_translated(&harness, &["無法開啟這份文件", "回上一頁"]);
}

#[test]
fn saving_and_zooming_change_language() {
    let files = Files::new();
    let path = files.write("a.md", "one\n\n>!two!<\n---\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.type_at_start(0, "mine ");
    harness.send(Message::Save);
    assert_status_translated(&harness, "已儲存，有 1 處防窺沒有生效：");
    harness.type_at_start(0, "again ");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    harness.send(Message::Save);
    assert_status_translated(&harness, "儲存失敗：無法讀取");
    harness.send(Message::Zoom(ZoomMessage::Larger));
    assert_window_translated(&harness, &["編輯"]);
}

#[test]
fn every_state_of_a_library_in_the_tree_changes_language() {
    let files = Files::new();
    std::fs::create_dir_all(files.path("books")).unwrap();
    let mut harness = with_libraries(&files, &[], &["books"]);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    assert_window_translated(&harness, &["沒有 Markdown 文件"]);
    let id = harness.browser.libraries.entries()[0].id().clone();
    let failed = Status::Failed(std::io::Error::other("denied").into());
    harness.send(Message::Library(LibraryMessage::Worker(id, failed)));
    harness.send(Message::Library(LibraryMessage::Open));
    assert_window_translated(&harness, &["無法建立索引：denied"]);
}
