use std::path::PathBuf;
use std::sync::Arc;
use std::{fs, io};

use voile_core::language::Reason;
use voile_core::library::Access;
use voile_core::search::SearchResults;

use super::harness::{Files, Harness};
use super::language_window::{assert_status_translated, assert_window_translated};
use super::search::{library_id, with_libraries};
use crate::browser::Message;
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::search::SearchMessage;
use crate::i18n::Phrase;

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

fn search(message: SearchMessage) -> Message {
    Message::Search(message)
}

pub(super) fn denied() -> Phrase {
    io::Error::other("denied").into()
}

pub(super) fn shelf(files: &Files, open: &[&str]) -> Harness {
    files.write("books/a.md", "# One\n\ntwo\n");
    files.write("books/b.md", "[one](a.md) two\n");
    files.write("books/sub/c.md", "---\ntags: [red, blue]\n---\n# Three\n");
    files.write("books/old.md", "---\narchived: true\n---\n# Old\n\ntwo\n");
    let open: Vec<PathBuf> = open.iter().map(|path| files.path(path)).collect();
    with_libraries(files, &open, &["books"])
}

#[test]
fn the_library_dialog_changes_language() {
    let files = Files::new();
    let mut harness = shelf(&files, &[]);
    let id = library_id(&harness, "books");
    let ready = |rebuilt| Status::Ready {
        count: 3,
        archived: 1,
        rebuilt,
    };
    let unavailable = Status::Unavailable {
        error: denied(),
        count: 1,
    };
    harness.send(library(LibraryMessage::Open));
    assert_window_translated(
        &harness,
        &["AI 權限", "可編輯", "文件數尚未得知", "準備中…"],
    );
    for (status, line, notice) in [
        (Status::Scanning { done: 1, total: 2 }, "掃描中 1／2", None),
        (unavailable, "無法存取（保留上次的索引）：denied", None),
        (
            Status::Failed(denied()),
            "無法建立索引：denied",
            Some("書庫「books」無法建立索引：denied"),
        ),
        (
            ready(true),
            "已就緒",
            Some("書庫「books」的索引已損毀，已重新建立"),
        ),
    ] {
        harness.send(library(LibraryMessage::Worker(id.clone(), status)));
        assert_window_translated(&harness, &[line]);
        if let Some(notice) = notice {
            assert_status_translated(&harness, notice);
        }
    }
    assert_window_translated(&harness, &["文件 3 份（已歸檔 1 份）"]);
    let task = harness.browser.refresh_tags();
    harness.drive(task);
    assert_window_translated(&harness, &["標籤（不含已歸檔的文件）"]);
    harness.send(library(LibraryMessage::SetAccess(
        id.clone(),
        Access::ReadOnly,
    )));
    assert_status_translated(&harness, "書庫「books」的 AI 權限是「唯讀」");
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    assert_status_translated(&harness, "無法新增書庫：");
    let problem = harness.status();
    assert_window_translated(&harness, &[&problem]);
    harness.send(library(LibraryMessage::Rescan(id.clone())));
    assert_status_translated(&harness, "開始重新掃描書庫「books」");
    harness.send(library(LibraryMessage::AskRemove(id.clone())));
    assert_window_translated(&harness, &["移除書庫", "要移除書庫「books」嗎？", "移除"]);
    harness.send(library(LibraryMessage::Remove(id.clone())));
    assert_status_translated(&harness, "已移除書庫「books」");
    harness.send(library(LibraryMessage::SetAccess(id, Access::Hidden)));
    assert_status_translated(&harness, "這個書庫已經不在清單中");
    harness.send(library(LibraryMessage::Open));
    assert_window_translated(&harness, &["還沒有書庫。按「新增書庫…」選一個資料夾。"]);
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    assert_status_translated(&harness, "已新增書庫「books」，開始掃描");
}

#[test]
fn the_welcome_page_lists_libraries_in_the_current_language() {
    let files = Files::new();
    let mut harness = shelf(&files, &[]);
    let id = library_id(&harness, "books");
    assert_window_translated(&harness, &["書庫", "文件數尚未得知　準備中…", "管理書庫…"]);
    for (status, line) in [
        (
            Status::Unavailable {
                error: denied(),
                count: 1,
            },
            "文件 1 份　無法存取",
        ),
        (Status::Failed(denied()), "文件 1 份　無法建立索引"),
    ] {
        harness.send(library(LibraryMessage::Worker(id.clone(), status)));
        assert_window_translated(&harness, &[line]);
    }
}

#[test]
fn searching_changes_language() {
    let files = Files::new();
    let mut harness = shelf(&files, &[]);
    fs::create_dir_all(files.path("more")).unwrap();
    harness.send(library(LibraryMessage::Chosen(Some(files.path("more")))));
    harness.send(search(SearchMessage::Show));
    let help = "輸入詞後按 Enter。多個詞以空白分開，文件要包含全部的詞；含空白的詞用引號包住。\
                在網址列輸入不是路徑的文字，或以「?」開頭，也會在這裡搜尋。";
    assert_window_translated(&harness, &["範圍", "全部", "標籤", help]);
    harness.send(search(SearchMessage::IncludeArchived(true)));
    let task = harness.browser.start_search("two".to_owned());
    harness.drive(task);
    assert_window_translated(&harness, &["搜尋：two", "找到 3 份文件", "已歸檔"]);
    assert_window_translated(&harness, &["a.md　在「One」　命中 1 處"]);
    harness.send(search(SearchMessage::Pick {
        index: 0,
        background: true,
    }));
    assert_status_translated(&harness, "已在背景分頁開啟：");
    let task = harness.browser.search_by_tag("red".to_owned());
    harness.drive(task);
    assert_window_translated(&harness, &["標籤：red", "標籤：red、blue"]);
    let entry = harness.browser.libraries.entries()[0].clone();
    let problem = (entry, Reason::new(io::Error::other("denied")));
    let page = &mut harness.browser.searches.page;
    page.batch = crate::browser::batch::Batch::default();
    page.results = Some(Arc::new(SearchResults {
        total: 7,
        problems: vec![problem],
        ..SearchResults::default()
    }));
    assert_window_translated(
        &harness,
        &[
            "書庫「books」無法搜尋：denied",
            "只列出分數最高的 0 份；請加上更多詞縮小範圍。",
        ],
    );
    let page = &mut harness.browser.searches.page;
    page.pending = Some(0);
    assert_window_translated(&harness, &["找到 7 份文件（更新中…）"]);
    harness.browser.searches.page.results = None;
    assert_window_translated(&harness, &["搜尋中…"]);
    let page = &mut harness.browser.searches.page;
    page.results = Some(Arc::default());
    page.tags = vec!["red".to_owned(), "blue".to_owned()];
    assert_window_translated(
        &harness,
        &["標籤：red、blue", "沒有找到符合這些標籤的文件。"],
    );
    harness.browser.searches.page.text = "none".to_owned();
    assert_window_translated(&harness, &["沒有找到包含「none」的文件。"]);
    let mut harness = Harness::new(&[]);
    let _ = harness.browser.start_search("two".to_owned());
    assert_status_translated(&harness, "沒有書庫可以搜尋");
}
