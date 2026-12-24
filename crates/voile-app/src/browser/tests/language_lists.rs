use std::sync::Arc;

use voile_core::bookmarks::{Bookmark, BookmarkStore, Visit, now};
use voile_core::document::Document;

use super::harness::{Files, Harness};
use super::language_library::{denied, shelf};
use super::language_window::{
    assert_status_translated, assert_view_translated, assert_window_translated,
};
use super::tag_picker;
use super::tagging::{add, tag};
use crate::browser::bookmarks::{BookmarkMessage, Bookmarks, Pane};
use crate::browser::outline::{Listing, OutlineMessage};
use crate::browser::tagging::TagMessage;
use crate::browser::{Browser, Message};

fn bookmark(message: BookmarkMessage) -> Message {
    Message::Bookmarks(message)
}

#[test]
fn bookmarks_and_visits_change_language() {
    let files = Files::new();
    let path = files.write("a.md", "# One\n\ntwo\n");
    files.write("config/bookmarks.json", "{ broken");
    files.write("config/visits.json", "{ broken");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    harness.browser.bookmarks = Bookmarks::open(BookmarkStore::new(files.path("config")));
    harness.send(bookmark(BookmarkMessage::Open(Pane::Bookmarks)));
    let problem = harness.browser.bookmarks.problem().expect("檔案損毀");
    let problem = problem.to_string();
    assert!(problem.starts_with("書籤檔已損毀，已改名為 "), "{problem}");
    assert!(
        problem.contains("\n閱讀紀錄檔已損毀，已改名為 "),
        "{problem}"
    );
    assert_window_translated(&harness, &["書籤", "閱讀紀錄", &problem]);
    harness.send(Message::CloseDialog);
    harness.send(bookmark(BookmarkMessage::Toggle));
    assert_status_translated(&harness, "已加入書籤：One");
    harness.send(bookmark(BookmarkMessage::Toggle));
    assert_status_translated(&harness, "已移除書籤：One");
    let document = Document::open(&path).unwrap();
    for (name, days) in [("x.md", 0), ("y.md", 3), ("z.md", 40), ("w.md", 800)] {
        let at = now() - days * 24 * 60 * 60 - 60 * 60;
        let state = &mut harness.browser.bookmarks;
        let path = files.path(name);
        state
            .list
            .add(Bookmark::capture(path.clone(), &document, 0, at));
        state.visits.record(Visit::new(path, &document, at));
    }
    for (pane, all, some, none) in [
        (
            Pane::Bookmarks,
            "共 4 個書籤",
            "符合 1 個書籤（共 4 個書籤）",
            "沒有符合「none」的項目（共 4 個書籤）",
        ),
        (
            Pane::Visits,
            "共 5 份文件",
            "符合 1 份文件（共 5 份文件）",
            "沒有符合「none」的項目（共 5 份文件）",
        ),
    ] {
        harness.send(bookmark(BookmarkMessage::Open(pane)));
        for (typed, line) in [("", all), ("x.md", some), ("none", none)] {
            harness.send(bookmark(BookmarkMessage::Filter(typed.to_owned())));
            assert_window_translated(&harness, &[line]);
        }
        harness.send(bookmark(BookmarkMessage::Filter(String::new())));
    }
    assert_window_translated(&harness, &["清除閱讀紀錄…"]);
    harness.send(bookmark(BookmarkMessage::Clear));
    assert_window_translated(&harness, &["確定要清除全部的閱讀紀錄嗎？", "清除", "取消"]);
    harness.send(bookmark(BookmarkMessage::ConfirmClear(true)));
    assert_status_translated(&harness, "已清除閱讀紀錄");
    assert_window_translated(
        &harness,
        &["還沒有閱讀紀錄。開啟的文件會依時間記在這裡（每份文件一筆，最多 500 份）。"],
    );
    harness.send(bookmark(BookmarkMessage::Show(Pane::Bookmarks)));
    assert_window_translated(
        &harness,
        &[
            "移除失效的書籤（4 個）",
            "失效：找不到檔案（可能已被刪除，或在書庫外、用其他程式移動）",
        ],
    );
    harness.send(bookmark(BookmarkMessage::Pick {
        pane: Pane::Bookmarks,
        path: files.path("x.md"),
        background: false,
    }));
    assert_status_translated(&harness, "找不到這份文件，可能已被移動、改名或刪除：");
    harness.send(bookmark(BookmarkMessage::RemoveMissing(Pane::Bookmarks)));
    assert_window_translated(
        &harness,
        &["還沒有書籤。在文件頁面按工具列的書籤圖示（Ctrl+D）加入；\
           加入時會記下畫面頂端所在的章節，開啟時跳到那裡。"],
    );
}

#[test]
fn the_outline_dialog_changes_language() {
    let files = Files::new();
    let mut harness = shelf(&files, &[]);
    files.write("empty/x.txt", "");
    let send = |harness: &mut Harness, message| harness.send(Message::Outline(message));
    send(&mut harness, OutlineMessage::Open(files.path("books")));
    assert_window_translated(
        &harness,
        &["大綱：books", "全部展開", "共 3 份文件，另有 1 份已歸檔"],
    );
    let archived = "符合 1 份文件（共 3 份），另有 1 份已歸檔";
    let nothing = "沒有符合「none」的標題或文件（共 3 份文件），另有 1 份已歸檔";
    for (typed, line) in [("one", archived), ("none", nothing)] {
        send(&mut harness, OutlineMessage::Filter(typed.to_owned()));
        assert_window_translated(&harness, &[line]);
    }
    send(&mut harness, OutlineMessage::IncludeArchived(true));
    for (typed, line) in [
        ("none", "沒有符合「none」的標題或文件（共 4 份文件）"),
        ("one", "符合 1 份文件（共 4 份）"),
        ("", "共 4 份文件"),
    ] {
        send(&mut harness, OutlineMessage::Filter(typed.to_owned()));
        assert_window_translated(&harness, &[line]);
    }
    assert_window_translated(&harness, &["已歸檔"]);
    let gone = OutlineMessage::Pick {
        path: files.path("books/none.md"),
        anchor: None,
        background: false,
    };
    send(&mut harness, gone);
    assert_status_translated(&harness, "找不到這份文件，可能已被移動、改名或刪除：");
    let kept = OutlineMessage::Pick {
        path: files.path("books/a.md"),
        anchor: None,
        background: true,
    };
    send(&mut harness, kept);
    assert_status_translated(&harness, "已在背景分頁開啟：");
    let page = harness.browser.outline.clone().expect("有大綱");
    for (listing, line) in [
        (Listing::Loading, "讀取索引中…"),
        (
            Listing::Ready(Arc::default()),
            "這個資料夾裡沒有 Markdown 文件。",
        ),
        (Listing::Failed(denied()), "無法列出大綱：denied"),
    ] {
        let mut page = page.clone();
        page.listing = listing;
        assert_view_translated(line, || Browser::outline_view(&page));
    }
    send(&mut harness, OutlineMessage::Open(files.path("empty")));
    let line = "無法列出大綱：這個資料夾不在任何書庫中（書庫可能已被移除）";
    assert_window_translated(&harness, &[line]);
}

#[test]
fn the_tag_bar_and_its_messages_change_language() {
    let files = Files::new();
    let (mut harness, _) = tag_picker::shelf(&files, "# One\n");
    let archive = |harness: &mut Harness| tag(harness, TagMessage::ToggleArchived);
    add(&mut harness, "red blue");
    assert_status_translated(&harness, "已新增標籤「red」「blue」並寫入檔案");
    add(&mut harness, "red");
    assert_status_translated(&harness, "已經有標籤「red」");
    tag(&mut harness, TagMessage::Remove("blue".to_owned()));
    assert_status_translated(&harness, "已移除標籤「blue」並寫入檔案");
    tag(&mut harness, TagMessage::Remove("blue".to_owned()));
    assert_status_translated(&harness, "沒有標籤「blue」");
    assert_window_translated(&harness, &["歸檔"]);
    archive(&mut harness);
    assert_status_translated(&harness, "已歸檔並寫入檔案");
    assert_window_translated(&harness, &["已歸檔", "取消歸檔"]);
    archive(&mut harness);
    assert_status_translated(&harness, "已取消歸檔並寫入檔案");
    harness.type_at_start(1, "mine ");
    add(&mut harness, "green");
    assert_status_translated(&harness, "已新增標籤「green」，儲存後才會寫入檔案");
    tag(&mut harness, TagMessage::Remove("green".to_owned()));
    assert_status_translated(&harness, "已移除標籤「green」，儲存後才會寫入檔案");
    archive(&mut harness);
    assert_status_translated(&harness, "已歸檔，儲存後才會寫入檔案");
    archive(&mut harness);
    assert_status_translated(&harness, "已取消歸檔，儲存後才會寫入檔案");
}

#[test]
fn the_tag_picker_changes_language_while_it_is_open() {
    let files = Files::new();
    let mut harness = shelf(&files, &["books/a.md"]);
    tag(&mut harness, TagMessage::Open);
    assert_window_translated(&harness, &["還沒有任何標籤，輸入名稱後按 Enter 新增。"]);
    tag(&mut harness, TagMessage::Input("new".to_owned()));
    assert_window_translated(&harness, &["新增「new」"]);
}
