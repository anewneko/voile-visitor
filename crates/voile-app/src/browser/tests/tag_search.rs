use voile_core::library::LibraryId;

use super::harness::{Files, Harness};
use super::icons::{click_at, removable_chip};
use super::search::with_libraries;
use super::tagging::{clicked, shows, tag};
use crate::browser::Message;
use crate::browser::dialog::Dialog;
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;

fn search(harness: &mut Harness, message: SearchMessage) {
    harness.send(Message::Search(message));
}

fn found(harness: &Harness) -> Vec<String> {
    let page = harness.browser.search_page();
    page.results.as_ref().map_or_else(Vec::new, |results| {
        results
            .hits
            .iter()
            .map(|hit| hit.document.relative.clone())
            .collect()
    })
}

fn title(harness: &Harness) -> String {
    harness.browser.search_page().title().to_string()
}

fn showing_search(harness: &Harness) -> bool {
    harness.browser.dialog == Some(Dialog::Search)
}

fn books(files: &Files) {
    files.write("books/a.md", "---\ntags: [Rust]\n---\n# 甲\n");
    files.write(
        "books/b.md",
        "---\ntags: [rust/iced]\narchived: true\n---\n# 乙\n",
    );
    files.write("books/c.md", "---\ntags: [筆記]\n---\n# 丙\n");
}

fn listed(harness: &mut Harness) {
    let task = harness.browser.refresh_tags();
    harness.drive(task);
}

fn library_id(harness: &Harness) -> LibraryId {
    harness.browser.libraries.entries()[0].id().clone()
}

#[test]
fn clicking_a_tag_on_a_document_searches_for_it() {
    let files = Files::new();
    books(&files);
    let a = files.path("books/a.md");
    let mut harness = with_libraries(&files, &[a], &["books"]);
    let filter = Message::Tagging(TagMessage::Filter("Rust".to_owned()));
    assert!(clicked(&harness.browser, "Rust").contains(&filter));
    harness.send(filter);
    assert!(showing_search(&harness));
    assert_eq!(title(&harness), "標籤：Rust");
    assert_eq!(found(&harness), ["a.md"]);
    assert_eq!(
        harness.browser.address,
        files.path("books/a.md").display().to_string()
    );
    assert!(removable_chip(&harness.browser, "Rust").is_some());
    assert!(shows(&harness.browser, "標籤：Rust"));
}

#[test]
fn the_filter_row_adds_removes_tags_and_includes_archived_documents() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    tag(&mut harness, TagMessage::Filter("rust".to_owned()));
    assert_eq!(found(&harness), ["a.md"]);
    assert!(shows(&harness.browser, "包含已歸檔"));
    search(&mut harness, SearchMessage::IncludeArchived(true));
    assert_eq!(found(&harness), ["a.md", "b.md"]);
    assert!(shows(&harness.browser, "已歸檔"));
    assert!(shows(&harness.browser, "標籤：rust/iced"));
    search(&mut harness, SearchMessage::AddTag("RUST/iced".to_owned()));
    assert_eq!(found(&harness), ["b.md"]);
    search(&mut harness, SearchMessage::AddTag("rust/ICED".to_owned()));
    let page = harness.browser.search_page();
    assert_eq!(page.tags, ["rust", "RUST/iced"]);
    let remove = Message::Search(SearchMessage::RemoveTag("rust".to_owned()));
    let chip = removable_chip(&harness.browser, "rust").expect("找得到篩選中的標籤");
    assert!(click_at(&harness.browser, chip.center()).contains(&remove));
    harness.send(remove);
    search(
        &mut harness,
        SearchMessage::RemoveTag("RUST/iced".to_owned()),
    );
    assert!(harness.browser.search_page().results.is_none());
    search(&mut harness, SearchMessage::Input("甲".to_owned()));
    search(&mut harness, SearchMessage::Submit);
    search(&mut harness, SearchMessage::AddTag("筆記".to_owned()));
    assert_eq!(found(&harness), Vec::<String>::new());
    assert!(shows(&harness.browser, "沒有找到包含「甲」的文件。"));
    search(&mut harness, SearchMessage::Input(String::new()));
    search(&mut harness, SearchMessage::Submit);
    assert_eq!(found(&harness), ["c.md"]);
}

#[test]
fn typing_in_the_address_bar_starts_without_the_tag_filter() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    tag(&mut harness, TagMessage::Filter("筆記".to_owned()));
    harness.send(Message::AddressChanged("甲".to_owned()));
    harness.send(Message::AddressSubmitted);
    assert!(showing_search(&harness));
    assert_eq!(title(&harness), "搜尋：甲");
    assert_eq!(harness.browser.search_page().tags, Vec::<String>::new());
    assert_eq!(found(&harness), ["a.md"]);
}

#[test]
fn the_library_page_lists_tags_and_archived_counts() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    listed(&mut harness);
    harness.send(Message::Library(LibraryMessage::Open));
    assert!(shows(&harness.browser, "Rust 1"));
    assert!(shows(&harness.browser, "筆記 1"));
    assert!(!shows(&harness.browser, "rust/iced 1"));
    let ready = Status::Ready {
        count: 3,
        archived: 1,
        rebuilt: false,
    };
    let id = library_id(&harness);
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
    assert!(shows(&harness.browser, "文件 3 份（已歸檔 1 份）"));
    let filter = Message::Tagging(TagMessage::Filter("筆記".to_owned()));
    assert!(clicked(&harness.browser, "筆記 1").contains(&filter));
    harness.send(filter);
    assert!(showing_search(&harness));
    assert_eq!(title(&harness), "標籤：筆記");
    assert_eq!(found(&harness), ["c.md"]);
}

#[test]
fn the_tag_filter_comes_back_after_a_restart() {
    let files = Files::new();
    books(&files);
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let mut first = Harness::with_stores(&[], &drafts, Some(&session));
    first.browser.libraries = with_libraries(&files, &[], &["books"]).browser.libraries;
    tag(&mut first, TagMessage::Filter("rust".to_owned()));
    search(&mut first, SearchMessage::IncludeArchived(true));
    first.send(Message::CloseRequested);
    drop(first);

    let second = Harness::with_stores(&[], &drafts, Some(&session));
    let page = second.browser.search_page();
    assert_eq!(page.tags, ["rust"]);
    assert!(page.include_archived);
    assert_eq!(title(&second), "標籤：rust");
    assert!(second.browser.dialog.is_none());
}
