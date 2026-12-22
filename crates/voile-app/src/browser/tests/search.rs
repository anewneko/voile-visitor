use std::path::PathBuf;

use iced::Settings;
use iced::keyboard::Modifiers;
use iced_test::simulator::Simulator;
use voile_core::library::{Library, LibraryId, Registry};

use super::harness::{Files, Harness, long_document};
use crate::browser::dialog::Dialog;
use crate::browser::library::{Libraries, LibraryMessage, Status};
use crate::browser::search::SearchMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::{Browser, Message};
use crate::render::DEFAULT_FONT;

const WINDOW: (f32, f32) = (1000.0, 700.0);

pub(super) fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

pub(super) fn with_libraries(files: &Files, paths: &[PathBuf], roots: &[&str]) -> Harness {
    let mut harness = Harness::new(paths);
    attach(&mut harness, files);
    for root in roots {
        let root = files.path(root);
        harness.send(Message::Library(LibraryMessage::Chosen(Some(root))));
    }
    harness.browser.status = None;
    index(&harness);
    harness
}

fn attach(harness: &mut Harness, files: &Files) {
    let registry = Registry::load(&files.path("config")).unwrap();
    harness.browser.libraries = Libraries::new(registry);
}

pub(super) fn index(harness: &Harness) {
    let registry = harness.browser.libraries.registry().unwrap();
    for entry in registry.entries() {
        let mut library = Library::open(entry, &registry.index_file(entry)).unwrap();
        library.scan(|_| {}).unwrap();
    }
}

pub(super) fn library_id(harness: &Harness, name: &str) -> LibraryId {
    let entries = harness.browser.libraries.entries();
    let entry = entries.iter().find(|entry| entry.name() == name).unwrap();
    entry.id().clone()
}

pub(super) fn type_address(harness: &mut Harness, text: &str) {
    harness.send(Message::AddressChanged(text.to_owned()));
    harness.send(Message::AddressSubmitted);
}

fn search(harness: &mut Harness, message: SearchMessage) {
    harness.send(Message::Search(message));
}

fn labels(harness: &Harness) -> Vec<String> {
    let browser = &harness.browser;
    browser
        .tabs
        .iter()
        .map(|tab| browser.marked_label(tab))
        .collect()
}

fn found(harness: &Harness) -> Vec<String> {
    let page = harness.browser.search_page();
    let results = page.results.as_ref().expect("已有結果");
    results
        .hits
        .iter()
        .map(|hit| hit.document.relative.clone())
        .collect()
}

fn on_search_tab(harness: &Harness) -> bool {
    harness.browser.dialog == Some(Dialog::Search)
}

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let view = browser.dialog_view().unwrap_or_else(|| browser.view());
    let mut ui = Simulator::with_size(settings(), WINDOW, view);
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

#[test]
fn words_typed_in_the_address_bar_open_the_search_dialog() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n\n## 整理\n\n書庫的索引\n");
    files.write("books/b.md", "# 乙\n\n其他內容\n");
    let x = files.write("x.md", "# 外面\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&x), &["books"]);
    type_address(&mut harness, "索引");
    assert_eq!(labels(&harness), ["x.md"]);
    assert!(on_search_tab(&harness));
    assert_eq!(found(&harness), ["a.md"]);
    assert_eq!(harness.browser.address, x.display().to_string());
    assert_eq!(harness.browser.title(), "x.md — Voile Visitor");
    assert!(shows(&harness.browser, "搜尋：索引"));
    assert!(shows(&harness.browser, "找到 1 份文件"));
    assert!(shows(&harness.browser, "a.md　在「甲 › 整理」　命中 1 處"));

    harness.send(Message::CloseDialog);
    type_address(&mut harness, "其他");
    assert_eq!(labels(&harness), ["x.md"]);
    assert!(on_search_tab(&harness));
    assert_eq!(found(&harness), ["b.md"]);

    harness.send(Message::Escape);
    type_address(&mut harness, "? docs/a");
    assert!(shows(&harness.browser, "搜尋：docs/a"));
    assert!(shows(&harness.browser, "沒有找到包含「docs/a」的文件。"));

    harness.send(Message::CloseDialog);
    type_address(&mut harness, "不存在/的檔案");
    assert_eq!(harness.browser.tabs.len(), 1);
    assert!(harness.is_missing());
    assert!(!on_search_tab(&harness));
}

#[test]
fn without_libraries_the_status_bar_explains_instead_of_searching() {
    let files = Files::new();
    let mut harness = Harness::new(&[]);
    attach(&mut harness, &files);
    type_address(&mut harness, "索引");
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(
        harness.status(),
        "沒有書庫可以搜尋（在「⋯」選單的「書庫」新增）"
    );
    assert_eq!(harness.browser.dialog, None);
}

#[test]
fn the_search_box_on_the_page_runs_a_new_query() {
    let files = Files::new();
    files.write("books/a.md", "書庫 Rust\n");
    files.write("books/b.md", "rust 與 iced\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "?");
    assert!(harness.browser.tabs.is_empty());
    assert!(on_search_tab(&harness));
    assert!(shows(&harness.browser, "搜尋"));
    search(&mut harness, SearchMessage::Input("RUST iced".to_owned()));
    search(&mut harness, SearchMessage::Submit);
    assert_eq!(found(&harness), ["b.md"]);
    assert!(shows(&harness.browser, "搜尋：RUST iced"));
    assert!(harness.browser.address.is_empty());
}

#[test]
fn scope_buttons_limit_the_search_to_one_library() {
    let files = Files::new();
    files.write("notes/a.md", "共同的詞\n");
    files.write("work/b.md", "共同的詞\n");
    let mut harness = with_libraries(&files, &[], &["notes"]);
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    type_address(&mut harness, "共同");
    assert!(!shows(&harness.browser, "範圍"));
    harness.send(Message::Library(LibraryMessage::Chosen(Some(
        files.path("work"),
    ))));
    index(&harness);
    type_address(&mut harness, "共同");
    assert_eq!(found(&harness).len(), 2);
    assert!(shows(&harness.browser, "範圍"));
    let work = SearchMessage::Scope(Some(files.path("work")));
    assert!(clicked(&harness.browser, "work").contains(&Message::Search(work.clone())));
    search(&mut harness, work);
    assert_eq!(found(&harness), ["b.md"]);
    let page = harness.browser.search_page();
    assert_eq!(
        page.results.as_ref().unwrap().hits[0].library.name(),
        "work"
    );
    assert!(
        clicked(&harness.browser, "全部").contains(&Message::Search(SearchMessage::Scope(None)))
    );
    search(&mut harness, SearchMessage::Scope(None));
    assert_eq!(found(&harness).len(), 2);
}

#[test]
fn picking_a_result_opens_the_document_at_the_hit() {
    let files = Files::new();
    let mut source = long_document("長文", &["甲", "乙"]);
    source.push_str("\n## 目標\n\n獨特的詞彙在這裡。\n\n");
    source.push_str(&long_document("續篇", &["丙"]));
    let path = files.write("books/long.md", &source);
    files.write("books/other.md", "也有獨特的詞彙\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "獨特");
    let index = found(&harness)
        .iter()
        .position(|name| name == "long.md")
        .unwrap();
    let pick = SearchMessage::Pick {
        index,
        background: false,
    };
    assert!(clicked(&harness.browser, "長文").contains(&Message::Search(pick.clone())));
    search(&mut harness, pick.clone());
    assert_eq!(harness.active_path(), path);
    assert!(!on_search_tab(&harness));
    let target = harness.heading_block("目標") + 1;
    assert_eq!(harness.top_block().0, target);

    harness.scroll_to(0);
    search(&mut harness, SearchMessage::Show);
    assert!(on_search_tab(&harness));
    assert!(shows(&harness.browser, "長文"));
    search(&mut harness, pick);
    assert!(!on_search_tab(&harness));
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.active_path(), path);
    assert_eq!(harness.top_block().0, target);
}

#[test]
fn ctrl_or_middle_click_opens_results_in_the_background() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n關鍵字關鍵字\n");
    let b = files.write("books/b.md", "# 乙\n\n關鍵字\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "關鍵字");
    search(
        &mut harness,
        SearchMessage::Pick {
            index: 0,
            background: true,
        },
    );
    assert!(on_search_tab(&harness));
    assert_eq!(harness.browser.tabs[0].path(), a);
    assert!(harness.status().starts_with("已在背景分頁開啟"));
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    search(
        &mut harness,
        SearchMessage::Pick {
            index: 1,
            background: false,
        },
    );
    assert!(on_search_tab(&harness));
    assert_eq!(harness.browser.tabs.len(), 2);
    assert!(harness.browser.tabs.iter().any(|tab| tab.path() == b));
}

#[test]
fn results_follow_library_updates() {
    let files = Files::new();
    files.write("books/a.md", "舊的內容\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "新詞");
    assert_eq!(found(&harness), Vec::<String>::new());
    files.write("books/b.md", "出現了新詞\n");
    index(&harness);
    let id = library_id(&harness, "books");
    let ready = Status::Ready {
        count: 2,
        archived: 0,
        rebuilt: false,
    };
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
    assert_eq!(found(&harness), ["b.md"]);
}

#[test]
fn the_library_page_has_a_search_box() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    harness.send(Message::Library(LibraryMessage::Open));
    assert!(
        clicked(&harness.browser, "搜尋").contains(&Message::Search(SearchMessage::LibrarySubmit))
    );
    search(&mut harness, SearchMessage::LibraryInput("甲".to_owned()));
    search(&mut harness, SearchMessage::LibrarySubmit);
    assert!(harness.browser.tabs.is_empty());
    assert!(on_search_tab(&harness));
    assert_eq!(found(&harness), ["a.md"]);
}

#[test]
fn the_search_conditions_come_back_after_a_restart_without_opening_the_dialog() {
    let files = Files::new();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    files.write("notes/a.md", "共同的詞\n");
    files.write("work/b.md", "共同的詞\n");
    let x = files.write("x.md", "# 外面\n");
    let mut first = Harness::with_stores(std::slice::from_ref(&x), &drafts, Some(&session));
    attach(&mut first, &files);
    for root in ["notes", "work"] {
        first.send(Message::Library(LibraryMessage::Chosen(Some(
            files.path(root),
        ))));
    }
    index(&first);
    type_address(&mut first, "共同");
    search(&mut first, SearchMessage::Scope(Some(files.path("work"))));
    assert_eq!(labels(&first), ["x.md"]);
    first.send(Message::CloseRequested);
    drop(first);

    let mut second = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(labels(&second), ["x.md"]);
    assert!(!on_search_tab(&second));
    attach(&mut second, &files);
    search(&mut second, SearchMessage::Show);
    assert!(on_search_tab(&second));
    assert_eq!(second.browser.search_page().input, "共同");
    assert_eq!(found(&second), ["b.md"]);
    assert_eq!(second.browser.address, x.display().to_string());
}

#[test]
fn hits_stay_marked_until_escape_or_editing() {
    let files = Files::new();
    files.write("books/a.md", "# 標題\n\n第一個關鍵字。\n\n第二個關鍵字。\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "關鍵字");
    let pick = SearchMessage::Pick {
        index: 0,
        background: false,
    };
    search(&mut harness, pick.clone());
    assert!(harness.loaded().page.has_marks());
    harness.send(Message::Escape);
    assert!(!harness.loaded().page.has_marks());

    search(&mut harness, pick);
    assert!(harness.loaded().page.has_marks());
    harness.type_at_start(2, "新");
    assert!(!harness.loaded().page.has_marks());
}

#[test]
fn the_menu_entry_brings_back_the_last_results_and_scroll_position() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n\n共同的詞\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    type_address(&mut harness, "共同");
    search(&mut harness, SearchMessage::Scrolled(120.0));
    harness.send(Message::Escape);
    assert!(!on_search_tab(&harness));
    search(&mut harness, SearchMessage::Show);
    assert!(on_search_tab(&harness));
    assert_eq!(found(&harness), ["a.md"]);
    assert!((harness.browser.search_page().scroll - 120.0).abs() < f32::EPSILON);
}
