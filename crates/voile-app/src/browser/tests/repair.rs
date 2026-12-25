use std::fs;
use std::path::PathBuf;

use iced::{Point, mouse};
use iced_test::simulator::Simulator;
use voile_core::draft::{ContentHash, Draft};
use voile_core::graph::{BrokenTarget, RepairOptions};

use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use super::search::settings;
use super::source_menu::{entries, pick};
use super::split::{block_bounds, button, click};
use crate::browser::dialog::Dialog;
use crate::browser::library::LibraryMessage;
use crate::browser::links::{LinkMessage, RepairForm, RepairMessage, Review, Stage};
use crate::browser::mode::Mode;
use crate::browser::{Browser, Message};

pub(super) const REPAIR: &str = "修復連結…";

pub(super) fn repair(harness: &mut Harness, message: RepairMessage) {
    harness.send(Message::Links(LinkMessage::Repair(message)));
}

pub(super) fn form(harness: &Harness) -> &RepairForm {
    match &harness.browser.dialog {
        Some(Dialog::Repair(form)) => form,
        other => panic!("修復彈窗應開著：{other:?}"),
    }
}

pub(super) fn options(harness: &Harness) -> &RepairOptions {
    form(harness).options.as_ref().expect("已列出候選")
}

fn review(harness: &Harness) -> &Review {
    match &form(harness).stage {
        Stage::Confirming(review) => review,
        other => panic!("應在確認畫面：{other:?}"),
    }
}

fn notes(harness: &Harness) -> Vec<String> {
    match &form(harness).stage {
        Stage::Finished { notes, .. } => notes.iter().map(ToString::to_string).collect(),
        other => panic!("應在結果畫面：{other:?}"),
    }
}

fn rows(harness: &Harness) -> Vec<(String, usize)> {
    review(harness)
        .rows
        .iter()
        .map(|row| (row.edit.relative.clone(), row.edit.edit.rewrite.count))
        .collect()
}

pub(super) fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), browser.view());
    ui.find(label).is_ok()
}

fn list(harness: &mut Harness) -> Vec<(String, BrokenTarget)> {
    if !harness.browser.is_showing(&Dialog::Library) {
        harness.send(Message::Library(LibraryMessage::Open));
    }
    let id = harness.browser.libraries.entries()[0].id().clone();
    if harness.browser.broken_result(&id).is_none() {
        index_changed(harness);
    }
    let found = harness.browser.broken_result(&id).expect("已列出");
    let found = found.as_ref().expect("沒有錯誤");
    found
        .iter()
        .map(|link| (link.relative.clone(), link.target.clone()))
        .collect()
}

pub(super) fn open_from_list(harness: &mut Harness, index: usize) {
    let target = list(harness)[index].1.clone();
    let from_list = true;
    repair(harness, RepairMessage::Open { target, from_list });
}

pub(super) fn right_click_link(harness: &mut Harness, block: usize) {
    let id = harness.active().id;
    let bounds = block_bounds(harness, id, block);
    let at = Point::new(bounds.x + 6.0, bounds.y + 10.0);
    button(
        harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Right),
    );
    assert!(harness.browser.organizer.context_open());
}

fn labels(harness: &Harness) -> Vec<String> {
    entries(harness).into_iter().map(|entry| entry.0).collect()
}

fn renamed_outside(files: &Files, open: &str) -> Harness {
    let old = files.write("books/指南.md", "# 指南\n\n## 安裝\n");
    files.write("books/a.md", "[一](指南.md#安裝)\r\n\r\n[二](指南.md)\r\n");
    files.write("books/sub/b.md", "[三](../指南.md)\n\n[四](/沒有.md)\n");
    let open = files.path(open);
    let mut harness = in_library(files, &[open]);
    fs::rename(old, files.path("books/安裝指南.md")).unwrap();
    index_changed(&mut harness);
    harness
}

fn read(path: &PathBuf) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn picking_one_candidate_from_the_list_reconnects_every_document() {
    let files = Files::new();
    let mut harness = renamed_outside(&files, "books/a.md");
    assert_eq!(harness.loaded().page.broken().len(), 2);
    assert_eq!(list(&mut harness).len(), 4);
    let id = harness.browser.libraries.entries()[0].id().clone();
    harness.send(Message::Links(LinkMessage::ToggleBroken(id)));
    assert!(shows(&harness.browser, "修復…"));
    open_from_list(&mut harness, 0);
    assert_eq!(options(&harness).candidates.len(), 1);
    assert!(shows(&harness.browser, "指南"));
    repair(&mut harness, RepairMessage::Pick(0));
    assert_eq!(
        rows(&harness),
        [("a.md".to_owned(), 2), ("sub/b.md".to_owned(), 1)]
    );
    assert!(read(&files.path("books/a.md")).contains("(指南.md#安裝)"));
    assert!(shows(&harness.browser, "修復 3 個連結"));
    repair(&mut harness, RepairMessage::Run);

    assert_eq!(
        read(&files.path("books/a.md")),
        "[一](安裝指南.md#安裝)\r\n\r\n[二](安裝指南.md)\r\n"
    );
    assert_eq!(
        read(&files.path("books/sub/b.md")),
        "[三](../安裝指南.md)\n\n[四](/沒有.md)\n"
    );
    assert!(harness.browser.is_showing(&Dialog::Library));
    assert_eq!(list(&mut harness).len(), 1);
    assert_eq!(harness.status(), "已修復 2 份文件中的 3 個連結");
    let loaded = harness.loaded();
    assert!(loaded.document.source().contains("安裝指南.md#安裝"));
    assert_eq!(loaded.page.broken().len(), 0);
}

#[test]
fn the_context_menu_and_the_list_lead_to_the_same_repair() {
    let files = Files::new();
    let mut harness = renamed_outside(&files, "books/a.md");
    open_from_list(&mut harness, 0);
    let listed = options(&harness).clone();
    repair(&mut harness, RepairMessage::Pick(0));
    let planned = review(&harness).plan.clone();
    let documents = rows(&harness);
    harness.send(Message::CloseDialog);

    right_click_link(&mut harness, 0);
    assert_eq!(labels(&harness)[0], REPAIR);
    pick(&mut harness, REPAIR);
    assert!(!harness.browser.organizer.context_open());
    assert_eq!(options(&harness), &listed);
    repair(&mut harness, RepairMessage::Pick(0));
    assert_eq!(review(&harness).plan, planned);
    assert_eq!(rows(&harness), documents);
    repair(&mut harness, RepairMessage::Run);
    assert!(harness.browser.dialog.is_none());
}

#[test]
fn only_red_links_offer_the_repair_and_locked_tabs_can_use_it() {
    let files = Files::new();
    let path = files.write(
        "books/a.md",
        "[好的](b.md)\n\n[斷的](c.md)後面的文字\n\n段落\n",
    );
    files.write("books/b.md", "# 乙\n");
    let mut harness = in_library(&files, &[path]);
    for (block, offered) in [(0, false), (1, true), (2, false)] {
        right_click_link(&mut harness, block);
        let found = labels(&harness).iter().any(|label| label == REPAIR);
        assert_eq!(found, offered, "{block}");
        harness.send(Message::Escape);
    }
    let id = harness.active().id;
    let bounds = block_bounds(&mut harness, id, 1);
    let beside = Point::new(bounds.x + 80.0, bounds.y + 10.0);
    let press = mouse::Event::ButtonPressed(mouse::Button::Right);
    button(&mut harness, beside, press);
    assert!(!labels(&harness).iter().any(|label| label == REPAIR));
    harness.send(Message::Escape);
    harness.send(Message::SetMode(Mode::Locked));
    right_click_link(&mut harness, 1);
    assert_eq!(labels(&harness)[0], REPAIR);
}

#[test]
fn a_changed_heading_is_repaired_from_the_page() {
    let files = Files::new();
    let path = files.write(
        "books/a.md",
        "[到安裝](#安裝步驟)\n\n## 安裝的步驟\n\n內文\n",
    );
    files.write("books/b.md", "[甲](a.md#安裝步驟)\n");
    let mut harness = in_library(&files, std::slice::from_ref(&path));
    right_click_link(&mut harness, 0);
    pick(&mut harness, REPAIR);
    assert!(shows(&harness.browser, "安裝的步驟"));
    assert!(!shows(&harness.browser, "建立缺少的文件…"));
    repair(&mut harness, RepairMessage::Pick(0));
    repair(&mut harness, RepairMessage::Run);
    assert_eq!(
        read(&path),
        "[到安裝](#安裝的步驟)\n\n## 安裝的步驟\n\n內文\n"
    );
    assert_eq!(read(&files.path("books/b.md")), "[甲](a.md#安裝的步驟)\n");
    assert_eq!(harness.loaded().page.broken().len(), 0);
}

#[test]
fn unchecked_unsaved_drafted_and_changed_documents_stay_untouched_with_a_reason() {
    let files = Files::new();
    let link = "[連結](old.md)\n";
    let paths: Vec<PathBuf> = ["改.md", "沒勾.md", "未存.md", "草稿.md", "別人.md"]
        .iter()
        .map(|name| files.write(&format!("books/{name}"), link))
        .collect();
    files.write("books/old2.md", "# 新\n");
    let mut harness = in_library(&files, &[paths[2].clone()]);
    harness.type_at_start(0, "未存");
    harness.send(Message::Escape);
    let draft = Draft::new(
        paths[3].clone(),
        ContentHash::of(link),
        "草稿內容\n".to_owned(),
    );
    harness.store().save(&draft).unwrap();

    open_from_list(&mut harness, 0);
    repair(&mut harness, RepairMessage::Pick(0));
    let shown: Vec<String> = rows(&harness).into_iter().map(|row| row.0).collect();
    assert_eq!(shown.len(), 3);
    let unchecked = shown.iter().position(|name| name == "沒勾.md").unwrap();
    repair(&mut harness, RepairMessage::Include(unchecked, false));
    assert!(shows(&harness.browser, "修復 2 個連結"));
    assert!(shows(&harness.browser, "不會更新的部分"));
    fs::write(&paths[4], "別人改的 [連結](old.md)\n").unwrap();
    repair(&mut harness, RepairMessage::Run);

    assert_eq!(read(&paths[0]), "[連結](old2.md)\n");
    for index in [1, 2, 3] {
        assert_eq!(read(&paths[index]), link, "{index}");
    }
    assert_eq!(read(&paths[4]), "別人改的 [連結](old.md)\n");
    let notes = notes(&harness);
    for (name, reason) in [
        ("沒勾.md", "沒有勾選"),
        ("未存.md", "有未存的變更或草稿"),
        ("草稿.md", "有未存的變更或草稿"),
        ("別人.md", "被其他程式修改過"),
    ] {
        assert!(
            notes
                .iter()
                .any(|note| note.starts_with(name) && note.contains(reason)),
            "{name}：{notes:?}"
        );
    }
    assert_eq!(notes.len(), 4);
    assert_eq!(
        harness.status(),
        "已修復 1 份文件中的 1 個連結；4 份沒有更新"
    );
    assert!(harness.active().is_modified());
    pick(&mut harness, "完成");
    assert!(harness.browser.is_showing(&Dialog::Library));
}

#[test]
fn a_broken_link_that_is_not_saved_yet_says_so() {
    let files = Files::new();
    let path = files.write("books/a.md", "段落\n");
    files.write("books/old2.md", "# 新\n");
    let mut harness = in_library(&files, std::slice::from_ref(&path));
    harness.type_at_start(0, "[新的](old.md) ");
    harness.send(Message::Escape);
    right_click_link(&mut harness, 0);
    pick(&mut harness, REPAIR);
    repair(&mut harness, RepairMessage::Pick(0));
    assert_eq!(rows(&harness), []);
    let warnings = review(&harness).warnings();
    assert!(
        warnings[0].to_string().starts_with("a.md：有未存的變更"),
        "{warnings:?}"
    );
    repair(&mut harness, RepairMessage::Run);
    assert_eq!(read(&path), "段落\n");
}

#[test]
fn closing_the_dialog_ignores_late_answers_and_escape_closes_it() {
    let files = Files::new();
    let mut harness = renamed_outside(&files, "books/a.md");
    open_from_list(&mut harness, 0);
    let stale = std::sync::Arc::new(Ok(options(&harness).clone()));
    harness.send(Message::Shortcut(Box::new(Message::Escape)));
    assert!(harness.browser.dialog.is_none());
    repair(&mut harness, RepairMessage::Listed(1, stale));
    assert!(harness.browser.dialog.is_none());
    open_from_list(&mut harness, 0);
    pick(&mut harness, "取消");
    assert!(harness.browser.is_showing(&Dialog::Library));
}

#[test]
fn the_repair_button_does_not_open_the_document() {
    let files = Files::new();
    let mut harness = renamed_outside(&files, "books/安裝指南.md");
    let id = harness.browser.libraries.entries()[0].id().clone();
    list(&mut harness);
    harness.send(Message::Links(LinkMessage::ToggleBroken(id)));
    let at = {
        let view = harness.browser.view();
        let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), view);
        ui.find("修復…").expect("有按鈕").bounds().center()
    };
    click(&mut harness, at);
    assert_eq!(harness.tab_paths().len(), 1);
    assert_eq!(options(&harness).links, 3);
}
