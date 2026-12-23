use std::fs;

use iced::Point;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::batch::BatchMessage;
use crate::browser::dialog::Dialog;
use crate::browser::organize::OrganizeMessage;
use crate::browser::search::SearchMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::tagging::TagMessage;
use crate::browser::{Browser, Message};
use crate::editor;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn books(files: &Files) {
    files.write("books/a.md", "---\ntags: [貓]\n---\n# 甲\n\n貓在睡\n");
    files.write("books/b.md", "---\ntags: [貓]\n---\n# 乙\n\n貓在叫\n");
    files.write("books/c.md", "---\ntags: [貓]\n---\n# 丙\n\n貓在跑\n");
}

fn batch(harness: &mut Harness, message: BatchMessage) {
    harness.send(Message::Search(SearchMessage::Batch(message)));
}

fn organize(harness: &mut Harness, message: OrganizeMessage) {
    harness.send(Message::Organize(message));
}

fn cats(harness: &mut Harness) -> Vec<(String, String)> {
    harness.send(Message::Tagging(TagMessage::Filter("貓".to_owned())));
    let page = harness.browser.search_page();
    let results = page.results.as_ref().expect("已有結果");
    results
        .hits
        .iter()
        .map(|hit| (hit.document.relative.clone(), hit.document.display_title()))
        .collect()
}

fn check(harness: &mut Harness, relative: &str) {
    let page = harness.browser.search_page();
    let index = page
        .results
        .as_ref()
        .expect("已有結果")
        .hits
        .iter()
        .position(|hit| hit.document.relative == relative)
        .expect("結果裡有這份");
    batch(harness, BatchMessage::Check(index, true));
}

fn selected(harness: &Harness) -> Vec<String> {
    let page = harness.browser.search_page();
    page.batch
        .selection
        .documents()
        .iter()
        .map(|document| document.relative.clone())
        .collect()
}

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

fn merging(browser: &Browser) -> bool {
    matches!(browser.dialog, Some(Dialog::Organize(_)))
}

#[test]
fn the_merge_button_needs_two_selected_documents() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    let shown = cats(&mut harness);
    check(&mut harness, &shown[0].0);
    assert_eq!(clicked(&harness.browser, "合併…"), Vec::<Message>::new());
    check(&mut harness, &shown[1].0);
    let merge = Message::Search(SearchMessage::Batch(BatchMessage::Merge));
    assert_eq!(clicked(&harness.browser, "合併…"), [merge]);
}

#[test]
fn merging_from_search_follows_the_result_order() {
    let files = Files::new();
    books(&files);
    let mut harness = with_libraries(&files, &[], &["books"]);
    let shown = cats(&mut harness);
    let (first, last) = (&shown[0], &shown[2]);
    check(&mut harness, &last.0);
    check(&mut harness, &first.0);
    assert_eq!(selected(&harness), [last.0.clone(), first.0.clone()]);
    batch(&mut harness, BatchMessage::Merge);
    assert!(merging(&harness.browser));
    assert!(shows(
        &harness.browser,
        &format!("1. {}　{}（合併到這份）", first.1, first.0)
    ));
    assert!(shows(
        &harness.browser,
        &format!("2. {}　{}", last.1, last.0)
    ));
    organize(&mut harness, OrganizeMessage::Plan);
    organize(&mut harness, OrganizeMessage::Run);
    assert!(harness.browser.dialog.is_none(), "{}", harness.status());
    let target = fs::read_to_string(files.path(&format!("books/{}", first.0))).unwrap();
    let merged = fs::read_to_string(files.path(&format!("books/{}", last.0)));
    assert!(merged.is_err(), "被併入的原檔已刪除");
    assert!(target.contains(&format!("# {}", last.1)));
    assert_eq!(selected(&harness), std::slice::from_ref(&first.0));
}

#[test]
fn merging_from_search_refuses_documents_being_edited_or_unsaved() {
    let files = Files::new();
    books(&files);
    let open = files.path("books/b.md");
    let mut harness = with_libraries(&files, std::slice::from_ref(&open), &["books"]);
    let heading = harness.heading_block("乙");
    harness.type_at_start(heading, "改");
    cats(&mut harness);
    check(&mut harness, "a.md");
    check(&mut harness, "b.md");
    batch(&mut harness, BatchMessage::Merge);
    assert_eq!(harness.browser.dialog, Some(Dialog::Search));
    assert_eq!(
        harness.status(),
        "請先離開編輯（按 Esc），再搬移、拆分或合併"
    );
    harness.send(Message::Editor(editor::Message::Close));
    assert!(harness.active().is_modified());
    batch(&mut harness, BatchMessage::Merge);
    assert_eq!(harness.browser.dialog, Some(Dialog::Search));
    assert!(
        harness.status().contains("未存的變更"),
        "{}",
        harness.status()
    );
}

#[test]
fn merging_from_search_stays_within_one_library() {
    let files = Files::new();
    books(&files);
    files.write("other/d.md", "---\ntags: [貓]\n---\n# 丁\n\n貓在吃\n");
    let mut harness = with_libraries(&files, &[], &["books", "other"]);
    cats(&mut harness);
    check(&mut harness, "a.md");
    check(&mut harness, "d.md");
    batch(&mut harness, BatchMessage::Merge);
    assert_eq!(harness.browser.dialog, Some(Dialog::Search));
    assert_eq!(harness.status(), "只能合併同一個書庫內的文件");
}

#[test]
fn shortcuts_close_the_context_menu() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n\n第一段文字。\n");
    let mut harness = Harness::new(&[path]);
    let open_context = OrganizeMessage::Measured {
        on_editor: false,
        at: Point::new(100.0, 200.0),
        y: 20.0,
        by_key: false,
        layout: None,
    };
    organize(&mut harness, open_context.clone());
    assert!(harness.browser.organizer.context_open());
    harness.send(Message::Shortcut(Box::new(Message::Sidebar(
        SidebarMessage::Toggle,
    ))));
    assert!(!harness.browser.organizer.context_open());
    assert!(!harness.browser.sidebar.is_shown());
    organize(&mut harness, open_context);
    harness.send(Message::Shortcut(Box::new(Message::Escape)));
    assert!(!harness.browser.organizer.context_open());
    assert!(!harness.browser.sidebar.is_shown());
}
