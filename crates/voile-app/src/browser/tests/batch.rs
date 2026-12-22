use std::fs;

use voile_core::batch::SkipReason;

use super::harness::{Files, Harness};
use super::search::with_libraries;
use super::tagging::shows;
use crate::browser::Message;
use crate::browser::batch::{Action, BatchMessage, Panel};
use crate::browser::search::SearchMessage;
use crate::browser::tagging::TagMessage;

fn send(harness: &mut Harness, message: BatchMessage) {
    harness.send(Message::Search(SearchMessage::Batch(message)));
}

fn books(files: &Files) {
    files.write("books/a.md", "---\ntags: [貓]\n---\n# 甲\n\n貓在睡\n");
    files.write("books/b.md", "---\ntags: [貓, 狗]\n---\n# 乙\n\n貓與狗\n");
    files.write("books/c.md", "---\ntags: [狗]\n---\n# 丙\n\n狗在跑\n");
}

fn filter(harness: &mut Harness, tag: &str) {
    harness.send(Message::Tagging(TagMessage::Filter(tag.to_owned())));
}

fn check(harness: &mut Harness, relative: &str) {
    let page = harness.browser.search_page().unwrap();
    let index = page
        .results
        .as_ref()
        .unwrap()
        .hits
        .iter()
        .position(|hit| hit.document.relative == relative)
        .unwrap();
    send(harness, BatchMessage::Check(index, true));
}

fn selected(harness: &Harness) -> Vec<String> {
    let page = harness.browser.search_page().unwrap();
    page.batch
        .selection
        .documents()
        .iter()
        .map(|document| document.relative.clone())
        .collect()
}

fn question(harness: &Harness) -> String {
    let page = harness.browser.search_page().unwrap();
    page.batch.pending.as_ref().unwrap().question()
}

fn on_disk(files: &Files, relative: &str) -> String {
    fs::read_to_string(files.path(relative)).unwrap()
}

#[test]
fn selection_survives_new_queries_and_clears_on_request() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    filter(&mut harness, "貓");
    check(&mut harness, "a.md");
    assert_eq!(selected(&harness), ["a.md"]);
    assert!(shows(&harness.browser, "已選 1 份"));
    filter(&mut harness, "狗");
    send(&mut harness, BatchMessage::SelectAll);
    assert_eq!(selected(&harness), ["a.md", "b.md", "c.md"]);
    filter(&mut harness, "貓");
    assert!(shows(
        &harness.browser,
        "已選 3 份（其中 1 份不在目前結果）"
    ));
    send(&mut harness, BatchMessage::Check(0, false));
    assert_eq!(selected(&harness).len(), 2);
    send(&mut harness, BatchMessage::Clear);
    assert_eq!(selected(&harness), Vec::<String>::new());
}

#[test]
fn adds_tags_to_selected_documents_after_confirmation() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    filter(&mut harness, "貓");
    send(&mut harness, BatchMessage::SelectAll);
    send(&mut harness, BatchMessage::Open(Action::AddTags));
    assert!(shows(&harness.browser, "加標籤…"));
    send(&mut harness, BatchMessage::Input("讀書 狗".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    assert_eq!(question(&harness), "對 2 份文件加上標籤「讀書、狗」？");
    assert!(shows(
        &harness.browser,
        "這個操作會直接寫入檔案，無法用 Ctrl+Z 復原。"
    ));
    assert_eq!(
        on_disk(&files, "books/a.md"),
        "---\ntags: [貓]\n---\n# 甲\n\n貓在睡\n"
    );
    send(&mut harness, BatchMessage::Confirm);
    assert_eq!(
        on_disk(&files, "books/a.md"),
        "---\ntags: [貓, 讀書, 狗]\n---\n# 甲\n\n貓在睡\n"
    );
    assert_eq!(
        on_disk(&files, "books/b.md"),
        "---\ntags: [貓, 狗, 讀書]\n---\n# 乙\n\n貓與狗\n"
    );
    assert_eq!(harness.status(), "加標籤：成功 2 份");
    let page = harness.browser.search_page().unwrap();
    assert!(page.batch.outcome.is_some());
    assert_eq!(page.batch.panel, Panel::Closed);
}

#[test]
fn remove_panel_offers_existing_tags_of_the_selection() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    filter(&mut harness, "貓");
    send(&mut harness, BatchMessage::SelectAll);
    send(&mut harness, BatchMessage::Open(Action::RemoveTags));
    assert!(shows(&harness.browser, "貓（2）"));
    assert!(shows(&harness.browser, "狗（1）"));
    send(&mut harness, BatchMessage::ToggleTag("貓".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    assert_eq!(question(&harness), "從 2 份文件移除標籤「貓」？");
    send(&mut harness, BatchMessage::Confirm);
    assert_eq!(on_disk(&files, "books/a.md"), "# 甲\n\n貓在睡\n");
    assert_eq!(
        on_disk(&files, "books/b.md"),
        "---\ntags: [狗]\n---\n# 乙\n\n貓與狗\n"
    );
}

#[test]
fn archive_skips_documents_with_unsaved_changes() {
    let files = Files::new();
    books(&files);
    let a = files.path("books/a.md");
    let mut harness = with_libraries(&files, std::slice::from_ref(&a), &["books"]);
    harness.type_at_start(2, "我的");
    filter(&mut harness, "貓");
    send(&mut harness, BatchMessage::SelectAll);
    send(&mut harness, BatchMessage::Open(Action::Archive));
    assert_eq!(question(&harness), "將 2 份文件歸檔？");
    assert!(shows(
        &harness.browser,
        "其中 1 份有未存的變更或草稿，會跳過（請先存檔或捨棄）。"
    ));
    send(&mut harness, BatchMessage::Confirm);
    assert_eq!(
        on_disk(&files, "books/a.md"),
        "---\ntags: [貓]\n---\n# 甲\n\n貓在睡\n"
    );
    assert_eq!(
        on_disk(&files, "books/b.md"),
        "---\ntags: [貓, 狗]\narchived: true\n---\n# 乙\n\n貓與狗\n"
    );
    assert_eq!(harness.status(), "歸檔：成功 1 份、跳過 1 份");
    let page = harness.browser.search_page().unwrap();
    let report = &page.batch.outcome.as_ref().unwrap().report;
    assert_eq!(report.skipped[0].path, a);
    assert_eq!(report.skipped[0].reason, SkipReason::Unsaved);
    assert!(shows(
        &harness.browser,
        "跳過 a.md：有未存的變更或草稿，請先存檔或捨棄"
    ));
}

#[test]
fn replace_previews_lets_documents_be_excluded_and_reloads_open_tabs() {
    let files = Files::new();
    books(&files);
    let b = files.path("books/b.md");
    let mut harness = with_libraries(&files, std::slice::from_ref(&b), &["books"]);
    filter(&mut harness, "貓");
    send(&mut harness, BatchMessage::SelectAll);
    send(&mut harness, BatchMessage::Open(Action::Replace));
    send(&mut harness, BatchMessage::Find("貓".to_owned()));
    send(&mut harness, BatchMessage::With("虎".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    assert!(shows(&harness.browser, "取代 2 份文件中的 2 處…"));
    send(&mut harness, BatchMessage::Apply);
    assert_eq!(
        question(&harness),
        "在 2 份文件中把「貓」取代為「虎」（共 2 處）？"
    );
    send(&mut harness, BatchMessage::Back);
    let page = harness.browser.search_page().unwrap();
    let Panel::Replace(state) = &page.batch.panel else {
        panic!("還在取代面板");
    };
    let rows = &state.result.as_ref().unwrap().rows;
    let a_row = rows
        .iter()
        .position(|row| row.preview.path.ends_with("a.md"))
        .unwrap();
    send(&mut harness, BatchMessage::Include(a_row, false));
    send(&mut harness, BatchMessage::Apply);
    send(&mut harness, BatchMessage::Confirm);
    assert_eq!(
        on_disk(&files, "books/a.md"),
        "---\ntags: [貓]\n---\n# 甲\n\n貓在睡\n"
    );
    assert_eq!(
        on_disk(&files, "books/b.md"),
        "---\ntags: [貓, 狗]\n---\n# 乙\n\n虎與狗\n"
    );
    assert_eq!(harness.status(), "取代文字：成功 1 份（共 1 處）");
    let open = harness
        .browser
        .tabs
        .iter()
        .find(|tab| tab.is_document())
        .unwrap();
    let loaded = open.content.loaded().unwrap();
    assert_eq!(
        loaded.document.source(),
        "---\ntags: [貓, 狗]\n---\n# 乙\n\n虎與狗\n"
    );
    assert!(!open.is_modified());
}

#[test]
fn replace_skips_documents_changed_after_preview() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    filter(&mut harness, "貓");
    send(&mut harness, BatchMessage::SelectAll);
    send(&mut harness, BatchMessage::Open(Action::Replace));
    send(&mut harness, BatchMessage::Find("貓".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    files.write("books/a.md", "# 甲\n\n貓貓\n");
    send(&mut harness, BatchMessage::Apply);
    send(&mut harness, BatchMessage::Confirm);
    assert_eq!(on_disk(&files, "books/a.md"), "# 甲\n\n貓貓\n");
    assert_eq!(
        on_disk(&files, "books/b.md"),
        "---\ntags: [貓, 狗]\n---\n# 乙\n\n與狗\n"
    );
    let page = harness.browser.search_page().unwrap();
    let report = &page.batch.outcome.as_ref().unwrap().report;
    assert_eq!(report.skipped[0].reason, SkipReason::Changed);
}

#[test]
fn closing_the_search_tab_drops_the_selection() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    filter(&mut harness, "貓");
    send(&mut harness, BatchMessage::SelectAll);
    harness.send(Message::CloseActiveTab);
    filter(&mut harness, "貓");
    assert_eq!(selected(&harness), Vec::<String>::new());
}

#[test]
fn changing_the_selection_discards_previews_and_confirmations() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    filter(&mut harness, "貓");
    check(&mut harness, "a.md");
    send(&mut harness, BatchMessage::Open(Action::Unarchive));
    assert_eq!(question(&harness), "將 1 份文件取消歸檔？");
    check(&mut harness, "b.md");
    assert!(
        harness
            .browser
            .search_page()
            .unwrap()
            .batch
            .pending
            .is_none()
    );
    send(&mut harness, BatchMessage::Open(Action::Replace));
    send(&mut harness, BatchMessage::Find("貓".to_owned()));
    send(&mut harness, BatchMessage::Submit);
    send(&mut harness, BatchMessage::Check(0, false));
    let page = harness.browser.search_page().unwrap();
    let Panel::Replace(state) = &page.batch.panel else {
        panic!("還在取代面板");
    };
    assert!(state.result.is_none());
    send(&mut harness, BatchMessage::Clear);
    let page = harness.browser.search_page().unwrap();
    assert_eq!(page.batch.panel, Panel::Closed);
}
