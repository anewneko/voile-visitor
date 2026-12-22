use std::fs;

use iced_test::simulator::Simulator;
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness};
use super::search::settings;
use crate::browser::dialog::Dialog;
use crate::browser::tab::TabId;
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::browser::{Browser, Message};
use crate::conflict::Prompt;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn ids(harness: &Harness) -> Vec<TabId> {
    harness.browser.tabs.iter().map(|tab| tab.id).collect()
}

fn pick(harness: &mut Harness, id: TabId, action: TabAction) {
    harness.send(Message::TabMenu(TabMenuMessage::Pick(id, action)));
}

fn show(harness: &mut Harness, id: TabId) {
    harness.send(Message::TabPressed(id));
    harness.send(Message::DragEnded);
}

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

fn opened(files: &Files, names: &[&str]) -> Harness {
    let paths: Vec<_> = names
        .iter()
        .map(|name| files.write(name, &format!("{name} 內文\n")))
        .collect();
    Harness::new(&paths)
}

#[test]
fn closing_the_others_keeps_and_shows_the_picked_tab() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md"]);
    harness.send(Message::NewTab);
    let b = ids(&harness)[1];
    pick(&mut harness, b, TabAction::CloseOthers);
    assert_eq!(ids(&harness), [b]);
    assert_eq!(harness.browser.active, Some(b));
    assert!(harness.browser.address.ends_with("b.md"));
    assert!(harness.browser.dialog.is_none());
}

#[test]
fn removing_several_tabs_shows_the_next_one_that_stays() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md", "d.md"]);
    let all = ids(&harness);
    show(&mut harness, all[1]);
    let task = harness.browser.remove_tabs(&[all[1], all[2]]);
    harness.drive(task);
    assert_eq!(harness.browser.active, Some(all[3]));
    let task = harness.browser.remove_tabs(&[all[3]]);
    harness.drive(task);
    assert_eq!(harness.browser.active, Some(all[0]));
}

#[test]
fn unsaved_tabs_ask_first_and_cancelling_closes_nothing() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md"]);
    let all = ids(&harness);
    harness.type_at_start(0, "甲改");
    show(&mut harness, all[1]);
    harness.type_at_start(0, "乙改");
    for cancel in [Message::CloseDialog, Message::Escape] {
        pick(&mut harness, all[2], TabAction::CloseOthers);
        assert!(matches!(harness.browser.dialog, Some(Dialog::CloseTabs(_))));
        assert_eq!(ids(&harness), all);
        assert_eq!(clicked(&harness.browser, "取消"), [Message::CloseDialog]);
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        assert!(
            ui.find("2 個分頁有未存的修改，草稿會保留，重開檔案時會還原。")
                .is_ok()
        );
        drop(ui);
        harness.send(cancel);
        assert!(harness.browser.dialog.is_none());
        assert_eq!(ids(&harness), all);
        assert_eq!(harness.browser.active, Some(all[1]));
    }
}

#[test]
fn confirmed_tabs_leave_drafts_that_come_back_on_reopening() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md"]);
    let all = ids(&harness);
    harness.type_at_start(0, "甲改");
    show(&mut harness, all[1]);
    harness.type_at_start(0, "乙改");
    for path in [files.path("a.md"), files.path("b.md")] {
        harness.store().remove(&path).expect("可刪除草稿");
    }
    pick(&mut harness, all[2], TabAction::CloseOthers);
    let messages = clicked(&harness.browser, "關閉");
    assert_eq!(messages, [Message::CloseTabs(vec![all[0], all[1]])]);
    for message in messages {
        harness.send(message);
    }
    assert!(harness.browser.dialog.is_none());
    assert_eq!(ids(&harness), [all[2]]);
    assert_eq!(harness.browser.active, Some(all[2]));
    for (name, text) in [("a.md", "甲改a.md 內文\n"), ("b.md", "乙改b.md 內文\n")] {
        let path = files.path(name);
        assert_eq!(fs::read_to_string(&path).unwrap(), format!("{name} 內文\n"));
        harness.send(Message::FilesChosen(vec![path]));
        assert_eq!(harness.loaded().document.source(), text);
        assert!(harness.active().is_modified());
    }
}

#[test]
fn closing_the_saved_ones_keeps_every_tab_with_unsaved_work() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md", "c.md", "d.md"]);
    harness.send(Message::NewTab);
    let all = ids(&harness);
    show(&mut harness, all[1]);
    harness.type_at_start(0, "改");
    show(&mut harness, all[2]);
    harness.type_at_start(0, "改");
    let draft = harness.loaded().document.source().to_owned();
    fs::write(files.path("c.md"), "別人改的\n").unwrap();
    harness.send(Message::Reload);
    assert_eq!(harness.prompt(), Some(Prompt::DraftConflict { draft }));
    assert!(!harness.active().is_modified());
    show(&mut harness, all[0]);
    pick(&mut harness, all[3], TabAction::CloseSaved);
    assert!(harness.browser.dialog.is_none());
    assert_eq!(ids(&harness), [all[1], all[2]]);
    assert_eq!(harness.browser.active, Some(all[1]));
}

#[test]
fn closing_the_saved_ones_can_empty_the_window() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md"]);
    let first = ids(&harness)[0];
    pick(&mut harness, first, TabAction::CloseSaved);
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(harness.browser.active, None);
}

#[test]
fn one_draft_cannot_hold_two_versions_so_nothing_closes() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md"]);
    let again = HistoryEntry::new(files.path("a.md"), None);
    let task = harness.browser.open_tab(again, true);
    harness.drive(task);
    let all = ids(&harness);
    let [first, second, other] = all[..] else {
        panic!("應有三個分頁")
    };
    harness.type_at_start(0, "一");
    let refused = |harness: &mut Harness, kept: TabId| {
        harness.browser.status = None;
        pick(harness, kept, TabAction::CloseOthers);
        assert_eq!(ids(harness), all);
        assert!(harness.browser.dialog.is_none());
        assert!(harness.status().contains("「a.md」開在多個分頁"));
    };
    refused(&mut harness, first);
    show(&mut harness, first);
    harness.type_at_start(0, "二");
    refused(&mut harness, second);
    refused(&mut harness, other);
}

#[test]
fn nothing_closes_when_the_draft_cannot_be_written() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md", "b.md"]);
    let all = ids(&harness);
    harness.type_at_start(0, "改");
    harness.browser.drafts = None;
    pick(&mut harness, all[1], TabAction::CloseOthers);
    harness.send(Message::CloseTabs(vec![all[0]]));
    assert_eq!(ids(&harness), all);
    assert!(harness.browser.dialog.is_none());
    assert!(harness.status().starts_with("無法保留草稿"));
}

#[test]
fn the_welcome_page_lists_drafts_of_the_tabs_just_closed() {
    let files = Files::new();
    let mut harness = opened(&files, &["a.md"]);
    harness.type_at_start(0, "改");
    harness.send(Message::NewTab);
    let all = ids(&harness);
    pick(&mut harness, all[1], TabAction::CloseOthers);
    harness.send(Message::CloseTabs(vec![all[0]]));
    assert_eq!(harness.browser.waiting_drafts, [files.path("a.md")]);
}
