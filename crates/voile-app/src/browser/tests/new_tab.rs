use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::keyboard::{Key, Modifiers};
use iced::widget::operation;
use iced::{Event, mouse};
use iced_test::simulator::Simulator;
use voile_core::draft::{ContentHash, Draft};

use super::harness::{Files, Harness, long_document};
use super::icons::click_icon;
use super::search::{settings, type_address, with_libraries};
use crate::browser::dialog::Dialog;
use crate::browser::input::shortcut;
use crate::browser::library::LibraryMessage;
use crate::browser::menu::MenuMessage;
use crate::browser::search::SearchMessage;
use crate::browser::tab::TabId;
use crate::browser::{Browser, Message};
use crate::theme::Icon;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn address_focused(harness: &mut Harness) -> bool {
    let focused = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&focused);
    harness.drive(
        operation::is_focused(Browser::address_id())
            .map(move |is| seen.store(is, Ordering::SeqCst))
            .discard(),
    );
    focused.load(Ordering::SeqCst)
}

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

fn ids(harness: &Harness) -> Vec<TabId> {
    harness.browser.tabs.iter().map(|tab| tab.id).collect()
}

fn two_documents(files: &Files) -> (Harness, [PathBuf; 2]) {
    let paths = [files.write("a.md", "# 甲\n"), files.write("b.md", "# 乙\n")];
    (Harness::new(&paths), paths)
}

fn open_new_tab(harness: &mut Harness) -> TabId {
    harness.send(Message::NewTab);
    harness.active().id
}

#[test]
fn plus_and_ctrl_t_ask_for_a_new_tab_while_ctrl_o_still_opens_files() {
    let ctrl = |c: char| {
        shortcut(
            &Key::Character(c.to_string().into()),
            Some(c),
            Modifiers::CTRL,
        )
    };
    assert_eq!(ctrl('t'), Some(Message::NewTab));
    assert_eq!(ctrl('T'), Some(Message::NewTab));
    assert_eq!(ctrl('o'), Some(Message::OpenDialog));
    let files = Files::new();
    let (mut harness, _) = two_documents(&files);
    assert!(click_icon(&harness.browser, Icon::Plus).contains(&Message::NewTab));
    harness.send(Message::Menu(MenuMessage::Open));
    assert!(
        clicked(&harness.browser, "開啟檔案…").contains(&Message::Menu(MenuMessage::Pick(
            Box::new(Message::OpenDialog)
        )))
    );
}

#[test]
fn a_new_tab_opens_last_shows_the_welcome_page_and_focuses_the_address_bar() {
    let files = Files::new();
    let (mut harness, [a, _]) = two_documents(&files);
    harness.send(Message::TabPressed(harness.browser.tabs[0].id));
    harness.send(Message::DragEnded);
    assert_eq!(harness.active_path(), a);
    assert!(!address_focused(&mut harness));
    let blank = open_new_tab(&mut harness);
    assert_eq!(ids(&harness).last(), Some(&blank));
    assert!(harness.active().is_blank());
    assert_eq!(harness.browser.title(), "新分頁 — Voile Visitor");
    assert_eq!(harness.browser.address, "");
    assert!(address_focused(&mut harness));
    assert!(shows(&harness.browser, "新分頁"));
    assert!(shows(&harness.browser, "ヴワルビジター"));
    assert!(clicked(&harness.browser, "開啟檔案…").contains(&Message::OpenDialog));
}

#[test]
fn files_opened_from_a_new_tab_open_in_that_tab_and_the_rest_in_new_ones() {
    let files = Files::new();
    let (mut harness, [a, b]) = two_documents(&files);
    let chosen = [files.write("c.md", "# 丙\n"), files.write("d.md", "# 丁\n")];
    let blank = open_new_tab(&mut harness);
    harness.send(Message::FilesChosen(chosen.to_vec()));
    assert_eq!(harness.active().id, blank);
    assert_eq!(harness.active_path(), chosen[0]);
    assert_eq!(
        harness.tab_paths(),
        [a.clone(), b.clone(), chosen[0].clone(), chosen[1].clone()]
    );

    let dropped = files.write("拖進來的.md", "# 拖放\n");
    let blank = open_new_tab(&mut harness);
    harness.send(Message::FileDropped(dropped.clone()));
    assert_eq!(harness.active().id, blank);
    assert_eq!(harness.active_path(), dropped);
    assert_eq!(harness.browser.tabs.len(), 5);

    let typed = files.write("打的.md", "# 網址列\n");
    let blank = open_new_tab(&mut harness);
    type_address(&mut harness, &typed.display().to_string());
    assert_eq!(harness.active().id, blank);
    assert_eq!(harness.active_path(), typed);
    assert_eq!(harness.browser.tabs.len(), 6);
    assert!(harness.active().history.can_go_back());
}

#[test]
fn back_returns_to_the_welcome_page_and_forward_to_the_same_spot() {
    let files = Files::new();
    let long = files.write("長.md", &long_document("長", &["一", "二"]));
    let mut harness = Harness::new(&[]);
    let blank = open_new_tab(&mut harness);
    harness.send(Message::FilesChosen(vec![long.clone()]));
    harness.scroll_to(15);
    harness.send(Message::Back);
    assert_eq!(harness.active().id, blank);
    assert!(harness.active().is_blank());
    assert_eq!(harness.browser.address, "");
    assert_eq!(harness.browser.title(), "新分頁 — Voile Visitor");
    assert!(!harness.active().history.can_go_back());
    harness.send(Message::Back);
    assert!(harness.active().is_blank());
    harness.send(Message::Forward);
    assert_eq!(harness.active_path(), long);
    assert_eq!(harness.top_block().0, 15);
}

#[test]
fn the_library_and_searches_open_over_a_new_tab_that_stays_put() {
    let files = Files::new();
    let magic = files.write("books/魔法.md", "# 魔法\n\n詠唱的方法\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    let blank = open_new_tab(&mut harness);
    harness.send(Message::Library(LibraryMessage::Open));
    assert_eq!(harness.browser.dialog, Some(Dialog::Library));
    assert_eq!(harness.active().id, blank);
    harness.send(Message::CloseDialog);
    type_address(&mut harness, "詠唱");
    assert_eq!(harness.browser.dialog, Some(Dialog::Search));
    assert_eq!(harness.active().id, blank);
    assert_eq!(harness.browser.tabs.len(), 1);
    harness.send(Message::Search(SearchMessage::Pick {
        index: 0,
        background: false,
    }));
    assert_eq!(harness.active_path(), magic);
    let kept = harness.browser.tabs.iter().find(|tab| tab.id == blank);
    assert!(kept.expect("新分頁還在").is_blank());
    assert_eq!(harness.browser.tabs.len(), 2);
}

#[test]
fn reload_save_and_lock_do_nothing_and_closing_does_not_ask() {
    let files = Files::new();
    let (mut harness, _) = two_documents(&files);
    let blank = open_new_tab(&mut harness);
    for message in [Message::Reload, Message::Save, Message::ToggleLock] {
        harness.send(message);
        assert!(harness.active().is_blank());
        assert!(!harness.active().is_locked());
    }
    harness.send(Message::CloseActiveTab);
    assert!(!ids(&harness).contains(&blank));
    assert_eq!(harness.browser.tabs.len(), 2);
}

#[test]
fn a_locked_document_left_for_the_welcome_page_is_locked_again_on_return() {
    let files = Files::new();
    let (mut harness, [a, _]) = two_documents(&files);
    open_new_tab(&mut harness);
    harness.send(Message::FilesChosen(vec![a.clone()]));
    harness.send(Message::ToggleLock);
    harness.send(Message::Back);
    assert!(harness.active().is_blank());
    assert_eq!(harness.browser.marked_label(harness.active()), "新分頁");
    assert!(!shows(&harness.browser, "原始文字"));
    harness.send(Message::ToggleLock);
    harness.send(Message::Forward);
    assert_eq!(harness.active_path(), a);
    assert!(harness.browser.active_locked());
}

#[test]
fn new_tabs_cycle_reorder_and_close_with_the_middle_button() {
    let files = Files::new();
    let (mut harness, _) = two_documents(&files);
    let blank = open_new_tab(&mut harness);
    let [a, b, _] = ids(&harness)[..] else {
        panic!("應有三個分頁")
    };
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.browser.active, Some(a));
    harness.send(Message::CycleTab { forward: false });
    assert_eq!(harness.browser.active, Some(blank));
    harness.send(Message::TabPressed(blank));
    harness.send(Message::TabHovered(a));
    harness.send(Message::DragEnded);
    assert_eq!(ids(&harness), [blank, a, b]);
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let label = ui.find("新分頁").expect("找得到分頁標題").bounds();
    let at = iced::Point::new(label.x + 4.0, label.y + 4.0);
    ui.point_at(at);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle)),
    ]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(messages.contains(&Message::CloseTab(blank)), "{messages:?}");
    harness.send(Message::CloseTab(blank));
    assert_eq!(ids(&harness), [a, b]);
}

#[test]
fn the_draft_list_of_a_new_tab_leaves_out_documents_already_open() {
    let files = Files::new();
    let (mut harness, [a, _]) = two_documents(&files);
    let elsewhere = files.write("另一份.md", "# 舊\n");
    let store = harness.store();
    for path in [&a, &elsewhere] {
        let base = ContentHash::of(std::fs::read_to_string(path).unwrap());
        store
            .save(&Draft::new(path.clone(), base, "# 草稿\n".to_owned()))
            .unwrap();
    }
    open_new_tab(&mut harness);
    assert_eq!(
        harness.browser.waiting_drafts,
        std::slice::from_ref(&elsewhere)
    );
    harness.send(Message::FilesChosen(vec![elsewhere.clone()]));
    assert_eq!(harness.active_path(), elsewhere);
    assert_eq!(harness.loaded().document.source(), "# 草稿\n");
}

#[test]
fn moving_a_document_rewrites_new_tab_histories_but_not_their_welcome_page() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[]);
    open_new_tab(&mut harness);
    harness.send(Message::FilesChosen(vec![a.clone()]));
    harness.send(Message::Back);
    let moved = files.path("子/a.md");
    harness.browser.relocate_histories(&a, &moved, false);
    let history = &harness.active().history;
    assert!(history.entries()[0].blank);
    assert_eq!(history.entries()[0].path, PathBuf::new());
    assert_eq!(history.entries()[1].path, moved);
    assert!(harness.active().is_blank());
}

#[test]
fn new_tabs_come_back_with_their_place_history_and_being_active() {
    let files = Files::new();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let a = files.write("a.md", "# 甲\n");
    let long = files.write("長.md", &long_document("長", &["一", "二"]));
    let mut first = Harness::with_stores(std::slice::from_ref(&a), &drafts, Some(&session));
    let opened = open_new_tab(&mut first);
    first.send(Message::FilesChosen(vec![long.clone()]));
    first.scroll_to(15);
    first.send(Message::Back);
    let plain = open_new_tab(&mut first);
    let document = first.browser.tabs[0].id;
    first.send(Message::TabPressed(plain));
    first.send(Message::TabHovered(document));
    first.send(Message::DragEnded);
    first.send(Message::TabPressed(opened));
    first.send(Message::DragEnded);
    assert_eq!(ids(&first), [plain, document, opened]);
    first.send(Message::CloseRequested);
    drop(first);

    let mut second = Harness::with_stores(&[], &drafts, Some(&session));
    let tabs = &second.browser.tabs;
    assert_eq!(tabs.len(), 3);
    assert!(tabs[0].is_blank());
    assert!(!tabs[0].history.can_go_forward());
    assert_eq!(tabs[1].path(), a);
    assert!(tabs[2].is_blank());
    assert_eq!(second.browser.active, Some(tabs[2].id));
    assert_eq!(second.browser.address, "");
    assert_eq!(second.browser.title(), "新分頁 — Voile Visitor");
    second.send(Message::Forward);
    assert_eq!(second.active_path(), long);
    assert_eq!(second.top_block().0, 15);
}
