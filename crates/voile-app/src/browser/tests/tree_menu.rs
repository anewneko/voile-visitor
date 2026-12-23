use std::fs;
use std::path::PathBuf;

use iced::keyboard::key::Named;
use iced::{Event, mouse};
use iced_test::futures::futures::StreamExt;
use iced_test::futures::futures::executor::block_on;
use iced_test::simulator::Simulator;
use voile_core::library::Registry;

use super::create::{ask, problem, type_text};
use super::harness::{Files, Harness};
use super::menu_keys::press;
use super::search::{library_id, settings, with_libraries};
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::dialog::Dialog;
use crate::browser::library::{Libraries, LibraryMessage};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::context::TreeMenuMessage;
use crate::browser::sidebar::created::{Watched, watch_created};
use crate::browser::sidebar::reveal::goal_id;
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 700.0);

pub(super) fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

pub(super) fn right_click(harness: &mut Harness, label: &str) {
    let at = {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        ui.find(label).expect("找得到這一列").bounds().center()
    };
    let press = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
    harness.interact(&[press(mouse::Button::Right)], mouse::Cursor::Available(at));
}

pub(super) fn pick(harness: &mut Harness, label: &str) {
    let messages: Vec<Message> = {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        let _ = ui.click(label).expect("找得到選單項目");
        ui.into_messages().collect()
    };
    for message in messages {
        harness.send(message);
    }
}

fn asked(harness: &Harness) -> (NewKind, PathBuf) {
    match &harness.browser.dialog {
        Some(Dialog::Create(form)) => (form.kind, form.folder.clone()),
        other => panic!("應該開了新增的彈窗：{other:?}"),
    }
}

pub(super) fn shelves() -> (Files, Harness) {
    let files = Files::new();
    files.write("books/alpha.md", "# 首篇\n");
    files.write("books/notes/inner.md", "# 內頁\n");
    files.write("papers/other.md", "# 別的\n");
    let outside = files.write("outside.md", "# 書庫外\n");
    let mut harness = with_libraries(&files, &[outside], &["books", "papers"]);
    refresh(&mut harness);
    let notes = files.path("books/notes");
    harness.send(Message::Sidebar(SidebarMessage::Expand(notes)));
    (files, harness)
}

pub(super) fn refresh(harness: &mut Harness) {
    let task = harness.browser.refresh_tree();
    harness.drive(task);
}

fn add_folder(harness: &mut Harness, parent: PathBuf, name: &str) {
    ask(harness, NewKind::Folder, parent);
    type_text(harness, name);
    press(harness, Named::Enter);
}

#[test]
fn every_row_creates_in_the_folder_it_belongs_to() {
    let (files, mut harness) = shelves();
    for (row, folder) in [
        ("books", "books"),
        ("papers", "papers"),
        ("notes", "books/notes"),
        ("inner.md", "books/notes"),
        ("alpha.md", "books"),
        ("other.md", "papers"),
    ] {
        for (label, kind) in [
            ("新增檔案…", NewKind::Document),
            ("新增資料夾…", NewKind::Folder),
        ] {
            right_click(&mut harness, row);
            assert!(harness.browser.sidebar.menu.is_open(), "{row}");
            pick(&mut harness, label);
            assert!(!harness.browser.sidebar.menu.is_open());
            assert_eq!(asked(&harness), (kind, files.path(folder)), "{row}");
            harness.send(Message::Escape);
        }
    }
    let notes = files.path("books/notes");
    assert!(harness.browser.sidebar.is_folder_open(&notes));
    assert_eq!(harness.tab_paths(), [files.path("outside.md")]);
}

#[test]
fn the_menu_closes_with_escape_outside_clicks_and_shortcuts() {
    let (_files, mut harness) = shelves();
    right_click(&mut harness, "notes");
    press(&mut harness, Named::Escape);
    assert!(!harness.browser.sidebar.menu.is_open());
    right_click(&mut harness, "notes");
    let outside = mouse::Cursor::Available(iced::Point::new(900.0, 600.0));
    let press_left = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    harness.interact(&[press_left], outside);
    assert!(!harness.browser.sidebar.menu.is_open());
    right_click(&mut harness, "notes");
    harness.send(Message::Shortcut(Box::new(Message::NewTab)));
    assert!(!harness.browser.sidebar.menu.is_open());
    assert_eq!(harness.browser.tabs.len(), 2);
}

#[test]
fn a_menu_of_a_removed_library_offers_nothing() {
    let (_files, mut harness) = shelves();
    right_click(&mut harness, "papers");
    let id = library_id(&harness, "papers");
    harness.send(Message::Library(LibraryMessage::Remove(id)));
    assert!(!shows(&harness.browser, "新增檔案…"));
    harness.send(Message::Sidebar(SidebarMessage::Menu(
        TreeMenuMessage::Close,
    )));
}

#[test]
fn a_new_folder_is_shown_and_can_take_a_document() {
    let (files, mut harness) = shelves();
    let notes = files.path("books/notes");
    let root = files.path("books");
    harness.send(Message::Sidebar(SidebarMessage::Expand(notes.clone())));
    harness.send(Message::Sidebar(SidebarMessage::Shelf(root.clone())));
    add_folder(&mut harness, notes.clone(), "fresh");
    assert_eq!(harness.browser.dialog, None);
    assert!(files.path("books/notes/fresh").is_dir());
    assert!(harness.browser.sidebar.is_shelf_open(&root));
    assert!(harness.browser.sidebar.is_folder_open(&notes));
    assert!(shows(&harness.browser, "fresh"));
    assert_eq!(harness.tab_paths(), [files.path("outside.md")]);
    right_click(&mut harness, "fresh");
    pick(&mut harness, "新增檔案…");
    assert_eq!(
        asked(&harness),
        (NewKind::Document, files.path("books/notes/fresh"))
    );
}

#[test]
fn a_new_folder_scrolls_into_view() {
    let files = Files::new();
    for index in 0..60 {
        files.write(&format!("books/f{index:02}/x.md"), "內文\n");
    }
    let mut harness = with_libraries(&files, &[], &["books"]);
    refresh(&mut harness);
    add_folder(&mut harness, files.path("books"), "zz");
    let row = harness.tree_row(goal_id());
    assert!(row.scrolled > 0.0, "{row:?}");
    assert!(row.is_visible(), "{row:?}");
}

#[test]
fn a_library_with_only_a_new_folder_lists_it() {
    let files = Files::new();
    fs::create_dir_all(files.path("empty")).unwrap();
    let mut harness = with_libraries(&files, &[], &["empty"]);
    refresh(&mut harness);
    assert!(shows(&harness.browser, "沒有 Markdown 文件"));
    add_folder(&mut harness, files.path("empty"), "first");
    assert!(shows(&harness.browser, "first"));
    assert!(!shows(&harness.browser, "沒有 Markdown 文件"));
}

#[test]
fn other_empty_folders_stay_hidden_and_taken_names_are_explained() {
    let (files, mut harness) = shelves();
    fs::create_dir_all(files.path("books/pictures")).unwrap();
    refresh(&mut harness);
    assert!(!shows(&harness.browser, "pictures"));
    add_folder(&mut harness, files.path("books"), "pictures");
    assert!(problem(&harness).unwrap().contains("已經存在"));
    assert_eq!(
        harness.browser.snapshot().sidebar.created,
        [""; 0].map(PathBuf::from)
    );
}

#[test]
fn new_folders_come_back_after_a_restart_until_they_are_deleted() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let fresh = files.path("books/fresh");
    let open = || {
        let mut harness = Harness::with_stores(&[], &drafts, Some(&session));
        let mut registry = Registry::load(&files.path("config")).unwrap();
        if registry.entries().is_empty() {
            registry.add(&files.path("books")).unwrap();
        }
        harness.browser.libraries = Libraries::new(registry);
        super::search::index(&harness);
        refresh(&mut harness);
        harness
    };
    let mut first = open();
    add_folder(&mut first, files.path("books"), "fresh");
    first.send(Message::CloseRequested);
    drop(first);

    let mut second = open();
    assert!(shows(&second.browser, "fresh"));
    let created = second.browser.snapshot().sidebar.created;
    assert_eq!(created, std::slice::from_ref(&fresh));
    fs::remove_dir(&fresh).unwrap();
    second.send(Message::Sidebar(SidebarMessage::Vanished));
    assert!(!shows(&second.browser, "fresh"));
    assert_eq!(second.browser.watched_folders(), Vec::<Watched>::new());
    second.send(Message::CloseRequested);
    drop(second);
    assert!(!fs::read_to_string(&session).unwrap().contains("created"));
}

#[test]
fn removing_the_library_forgets_its_new_folders_only() {
    let (files, mut harness) = shelves();
    add_folder(&mut harness, files.path("books"), "one");
    add_folder(&mut harness, files.path("papers"), "two");
    assert_eq!(harness.browser.watched_folders().len(), 2);
    let id = library_id(&harness, "books");
    harness.send(Message::Library(LibraryMessage::Remove(id)));
    let created = harness.browser.snapshot().sidebar.created;
    assert_eq!(created, [files.path("papers/two")]);
    assert!(files.path("books/one").is_dir());
}

#[test]
fn deleting_a_new_folder_is_noticed_while_the_app_runs() {
    let files = Files::new();
    let folder = files.path("books/fresh");
    fs::create_dir_all(&folder).unwrap();
    let mut reports = Box::pin(watch_created(&Watched {
        root: files.path("books"),
        folders: vec![folder.clone()],
    }));
    fs::remove_dir(&folder).unwrap();
    assert_eq!(block_on(reports.next()), Some(()));
}

#[test]
fn a_folder_that_disappeared_before_naming_is_explained() {
    let (files, mut harness) = shelves();
    let gone = files.path("books/gone");
    harness.send(Message::Create(CreateMessage::Ask(
        NewKind::Document,
        gone.clone(),
    )));
    type_text(&mut harness, "a");
    press(&mut harness, Named::Enter);
    assert!(problem(&harness).unwrap().contains("不存在"));
    assert!(!gone.exists());
}
