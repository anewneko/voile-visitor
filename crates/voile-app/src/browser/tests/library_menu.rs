use std::fs;
use std::path::Path;

use iced::keyboard::key::Named;
use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;
use voile_core::library::{LibraryEntry, LibraryId};

use super::create::type_text;
use super::harness::{Files, Harness};
use super::menu_keys::press;
use super::search::{index, library_id, settings, with_libraries};
use super::tree_menu::{pick, refresh, right_click, shelves, shows};
use crate::browser::Message;
use crate::browser::dialog::Dialog;
use crate::browser::library::{Libraries, LibraryMessage, Status};
use crate::browser::search::SearchMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::context::TreeMenuMessage;

const WINDOW: (f32, f32) = (1000.0, 700.0);
const BLANK: Point = Point::new(120.0, 640.0);
const ADD: usize = 0;
const MANAGE: usize = 1;
const LIBRARIES: [&str; 2] = ["books", "papers"];

fn open_menu(harness: &mut Harness, files: &Files, library: &str) {
    right_click(harness, library);
    unhover(harness, &files.path(library));
}

fn unhover(harness: &mut Harness, folder: &Path) {
    let left = SidebarMessage::Hover(folder.to_path_buf(), false);
    harness.send(Message::Sidebar(left));
}

fn choose(harness: &mut Harness, files: &Files, library: &str, label: &str) {
    open_menu(harness, files, library);
    pick(harness, label);
}

fn right_click_blank(harness: &mut Harness) {
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
    harness.interact(&[press], mouse::Cursor::Available(BLANK));
}

fn picked(harness: &Harness, label: &str) -> Option<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("選單裡有「{label}」"));
    ui.into_messages().find_map(|message| match message {
        Message::Sidebar(SidebarMessage::Menu(TreeMenuMessage::Pick(message))) => Some(*message),
        _ => None,
    })
}

fn report(harness: &mut Harness, id: LibraryId, status: Status) {
    harness.send(Message::Library(LibraryMessage::Worker(id, status)));
}

fn ready(harness: &mut Harness, library: &str) {
    index(harness);
    let id = library_id(harness, library);
    let status = Status::Ready {
        count: 2,
        archived: 0,
        rebuilt: false,
    };
    report(harness, id, status);
}

fn names(harness: &Harness) -> Vec<String> {
    let entries = harness.browser.libraries.entries();
    entries.iter().map(LibraryEntry::name).collect()
}

fn search_is_focused(harness: &mut Harness) -> bool {
    let input = &harness.browser.search_page().input;
    let before = input.clone();
    type_text(harness, "x");
    let typed = harness.browser.search_page().input == format!("{before}x");
    harness.send(Message::Search(SearchMessage::Input(before)));
    typed
}

#[test]
fn search_opens_with_the_chosen_library_and_the_last_words() {
    let (files, mut harness) = shelves();
    harness.send(Message::Search(SearchMessage::Input("首篇".to_owned())));
    harness.send(Message::Search(SearchMessage::Submit));
    for (library, hits) in [("papers", 0), ("books", 1)] {
        choose(&mut harness, &files, library, "在這個書庫搜尋…");
        assert_eq!(harness.browser.dialog, Some(Dialog::Search));
        let page = harness.browser.search_page();
        assert_eq!(page.library, Some(files.path(library)));
        assert_eq!((page.input.as_str(), page.text.as_str()), ("首篇", "首篇"));
        let results = page.results.as_ref().expect("用上次的詞重新搜尋");
        assert_eq!(results.hits.len(), hits, "{library}");
        assert!(search_is_focused(&mut harness), "{library}");
        harness.send(Message::Escape);
    }
}

#[test]
fn the_outline_and_its_hover_button_list_the_same_library() {
    let (files, mut harness) = shelves();
    for library in LIBRARIES {
        choose(&mut harness, &files, library, "大綱");
        assert_eq!(harness.browser.dialog, Some(Dialog::Outline));
        let page = harness.browser.outline.as_ref().expect("有大綱");
        assert_eq!(page.folder, files.path(library));
        harness.send(Message::Escape);
    }
    let hovered = SidebarMessage::Hover(files.path("books"), true);
    harness.send(Message::Sidebar(hovered));
    assert!(shows(&harness.browser, "大綱"));
}

#[test]
fn collapsing_everything_leaves_the_library_open_and_others_alone() {
    let files = Files::new();
    files.write("books/notes/deep/bottom.md", "# 底層\n");
    files.write("papers/drafts/other.md", "# 別的\n");
    let mut harness = with_libraries(&files, &[], &LIBRARIES);
    refresh(&mut harness);
    let folders = ["books/notes", "books/notes/deep", "papers/drafts"];
    for folder in folders {
        harness.send(Message::Sidebar(SidebarMessage::Expand(files.path(folder))));
    }
    choose(&mut harness, &files, "books", "全部收合");
    let sidebar = &harness.browser.sidebar;
    assert!(sidebar.is_shelf_open(&files.path("books")));
    let open = folders.map(|folder| sidebar.is_folder_open(&files.path(folder)));
    assert_eq!(open, [false, false, true]);
    assert!(shows(&harness.browser, "notes"));
}

#[test]
fn collapsed_folders_stay_closed_after_updates_saves_and_reloads() {
    let files = Files::new();
    let bottom = files.write("books/notes/deep/bottom.md", "底層\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&bottom), &["books"]);
    refresh(&mut harness);
    let folders = [files.path("books/notes"), files.path("books/notes/deep")];
    let any_open = |harness: &Harness| {
        let sidebar = &harness.browser.sidebar;
        folders.iter().any(|folder| sidebar.is_folder_open(folder))
    };
    assert!(any_open(&harness));
    choose(&mut harness, &files, "books", "全部收合");
    assert!(!any_open(&harness));
    files.write("books/notes/later.md", "# 新來的\n");
    ready(&mut harness, "books");
    assert!(!any_open(&harness), "索引更新");
    harness.type_at_start(0, "改");
    harness.send(Message::Save);
    assert_eq!(fs::read_to_string(&bottom).unwrap(), "改底層\n");
    ready(&mut harness, "books");
    assert!(!any_open(&harness), "儲存");
    harness.send(Message::Reload);
    ready(&mut harness, "books");
    assert!(!any_open(&harness), "重新載入");
}

#[test]
fn collapsing_also_cancels_a_document_still_waiting_to_be_listed() {
    let files = Files::new();
    files.write("books/notes/a.md", "# 甲\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    refresh(&mut harness);
    let late = files.write("books/notes/late.md", "# 晚到\n");
    harness.send(Message::Sidebar(SidebarMessage::Open(late.clone())));
    assert_eq!(harness.active_path(), late);
    choose(&mut harness, &files, "books", "全部收合");
    ready(&mut harness, "books");
    let notes = files.path("books/notes");
    assert!(!harness.browser.sidebar.is_folder_open(&notes));
}

#[test]
fn rescanning_restarts_only_the_chosen_library() {
    for library in LIBRARIES {
        let (files, mut harness) = shelves();
        choose(&mut harness, &files, library, "重新掃描");
        assert!(shows(
            &harness.browser,
            &format!("開始重新掃描書庫「{library}」")
        ));
        let jobs = harness.browser.libraries.jobs();
        let rebuilt: Vec<String> = jobs
            .iter()
            .filter(|job| job.rebuild)
            .map(|job| job.entry.name())
            .collect();
        assert_eq!(rebuilt, [library]);
    }
}

#[test]
fn removing_asks_first_and_names_the_library_and_its_folder() {
    let (files, mut harness) = shelves();
    for cancel in ["取消", "Esc"] {
        choose(&mut harness, &files, "papers", "移除書庫…");
        assert!(shows(&harness.browser, "要移除書庫「papers」嗎？"));
        let root = files.path("papers").display().to_string();
        assert!(shows(&harness.browser, &root));
        assert!(shows(
            &harness.browser,
            "只從書庫清單移除並刪除索引，資料夾裡的檔案不受影響。"
        ));
        if cancel == "Esc" {
            press(&mut harness, Named::Escape);
        } else {
            pick(&mut harness, cancel);
        }
        assert_eq!(harness.browser.dialog, None, "{cancel}");
        assert_eq!(names(&harness), LIBRARIES, "{cancel}");
        assert!(shows(&harness.browser, "other.md"));
    }
}

#[test]
fn confirming_removes_the_chosen_library_and_keeps_its_files() {
    for (library, kept, document) in [
        ("papers", "books", "papers/other.md"),
        ("books", "papers", "books/notes/inner.md"),
    ] {
        let (files, mut harness) = shelves();
        let registry = harness.browser.libraries.registry().unwrap();
        let entry = registry.get(&library_id(&harness, library)).unwrap();
        let index = registry.index_file(entry);
        assert!(index.exists());
        choose(&mut harness, &files, library, "移除書庫…");
        pick(&mut harness, "移除");
        assert_eq!(harness.browser.dialog, None);
        assert_eq!(names(&harness), [kept]);
        assert!(!index.exists());
        assert!(files.path(document).is_file());
    }
}

#[test]
fn a_library_removed_meanwhile_is_left_alone() {
    let (files, mut harness) = shelves();
    let id = library_id(&harness, "papers");
    let remove = Message::Library(LibraryMessage::Remove(id.clone()));
    open_menu(&mut harness, &files, "papers");
    let rescan = picked(&harness, "重新掃描").expect("可以重新掃描");
    harness.send(remove.clone());
    let late = TreeMenuMessage::Pick(Box::new(rescan));
    harness.send(Message::Sidebar(SidebarMessage::Menu(late)));
    assert!(!harness.browser.sidebar.menu.is_open());
    assert!(
        harness
            .browser
            .libraries
            .jobs()
            .iter()
            .all(|job| !job.rebuild)
    );
    for message in [
        Message::Library(LibraryMessage::AskRemove(id.clone())),
        Message::Search(SearchMessage::ShowIn(id.clone())),
        Message::Sidebar(SidebarMessage::CollapseAll(id)),
        remove,
    ] {
        harness.send(message);
        assert_eq!(harness.browser.dialog, None);
    }
    assert_eq!(names(&harness), ["books"]);
    assert_eq!(harness.browser.search_page().library, None);
}

#[test]
fn the_blank_area_adds_and_manages_with_or_without_libraries() {
    let (_files, listed) = shelves();
    let empty = Files::new();
    let unlisted = with_libraries(&empty, &[], &[]);
    for mut harness in [listed, unlisted] {
        right_click_blank(&mut harness);
        assert!(harness.browser.sidebar.menu.is_open());
        assert!(!shows(&harness.browser, "重新掃描"));
        for usable in [ADD, MANAGE] {
            press(&mut harness, Named::ArrowDown);
            assert_eq!(harness.browser.highlight, Some(usable));
        }
        press(&mut harness, Named::Enter);
        assert!(!harness.browser.sidebar.menu.is_open());
        assert_eq!(harness.browser.dialog, Some(Dialog::Library));
    }
}

#[test]
fn both_menus_add_a_library_the_same_way() {
    let (files, mut harness) = shelves();
    let add = Some(Message::Library(LibraryMessage::Add));
    open_menu(&mut harness, &files, "books");
    assert_eq!(picked(&harness, "新增書庫…"), add);
    assert_eq!(
        picked(&harness, "管理書庫…"),
        Some(Message::Library(LibraryMessage::Open))
    );
    press(&mut harness, Named::Escape);
    right_click_blank(&mut harness);
    assert_eq!(picked(&harness, "新增書庫…"), add);
}

#[test]
fn right_clicking_a_library_neither_opens_nor_closes_it() {
    let (files, mut harness) = shelves();
    let root = files.path("books");
    for open in [true, false] {
        open_menu(&mut harness, &files, "books");
        assert_eq!(harness.browser.sidebar.is_shelf_open(&root), open);
        press(&mut harness, Named::Escape);
        harness.send(Message::Sidebar(SidebarMessage::Shelf(root.clone())));
    }
}

#[test]
fn a_library_that_is_not_listed_yet_only_offers_what_works() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_libraries(&files, &[], &["books"]);
    let id = library_id(&harness, "books");
    let unavailable = Status::Unavailable {
        reason: "裝置未就緒".to_owned(),
        count: 1,
    };
    for status in [Status::Scanning { done: 0, total: 1 }, unavailable] {
        report(&mut harness, id.clone(), status);
        open_menu(&mut harness, &files, "books");
        for label in ["大綱", "全部收合"] {
            assert_eq!(picked(&harness, label), None, "{label}");
        }
        for label in ["在這個書庫搜尋…", "重新掃描", "移除書庫…", "新增書庫…"]
        {
            assert!(picked(&harness, label).is_some(), "{label}");
        }
        press(&mut harness, Named::Escape);
    }
    refresh(&mut harness);
    open_menu(&mut harness, &files, "books");
    for label in ["大綱", "全部收合"] {
        assert!(picked(&harness, label).is_some(), "{label}");
    }
}

#[test]
fn an_unreadable_list_of_libraries_cannot_be_added_to() {
    let mut harness = Harness::new(&[]);
    harness.browser.libraries = Libraries::default();
    right_click_blank(&mut harness);
    press(&mut harness, Named::ArrowDown);
    assert_eq!(harness.browser.highlight, Some(MANAGE));
    press(&mut harness, Named::Enter);
    assert_eq!(harness.browser.dialog, Some(Dialog::Library));
}

#[test]
fn searching_from_the_menu_focuses_even_when_nothing_was_searched_before() {
    let (files, mut harness) = shelves();
    choose(&mut harness, &files, "books", "在這個書庫搜尋…");
    assert!(harness.browser.search_page().results.is_none());
    assert!(search_is_focused(&mut harness));
}
