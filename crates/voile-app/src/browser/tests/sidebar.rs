use std::path::PathBuf;

use iced::keyboard::Modifiers;
use iced_test::simulator::Simulator;
use voile_core::library::Folder;

use super::harness::{Files, Harness};
use super::icons::click_icon;
use super::search::{index, library_id, settings, with_libraries};
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::{Browser, Message};
use crate::theme::Icon;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn shelf() -> (Files, Vec<PathBuf>) {
    let files = Files::new();
    let paths = vec![
        files.write("books/zeta.md", "# 末篇\n"),
        files.write("books/alpha.md", "# 首篇\n"),
        files.write("books/notes/inner.md", "# 內頁\n"),
        files.write("books/notes/deep/bottom.md", "# 底層\n"),
    ];
    files.write("books/readme.txt", "不是 Markdown\n");
    (files, paths)
}

fn listed(files: &Files, paths: &[PathBuf]) -> Harness {
    let mut harness = with_libraries(files, paths, &["books"]);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    harness
}

fn tree(harness: &Harness) -> Folder {
    let id = library_id(harness, "books");
    harness
        .browser
        .sidebar
        .tree(&id)
        .expect("已讀到檔案樹")
        .clone()
        .expect("檔案樹可讀")
}

fn sidebar(harness: &mut Harness, message: SidebarMessage) {
    harness.send(Message::Sidebar(message));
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

#[test]
fn folders_come_first_and_only_markdown_documents_are_listed() {
    let (files, _) = shelf();
    let harness = listed(&files, &[]);
    let tree = tree(&harness);
    let folders: Vec<&str> = tree.folders.iter().map(|f| f.name.as_str()).collect();
    let documents: Vec<&str> = tree.documents.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(folders, ["notes"]);
    assert_eq!(documents, ["alpha.md", "zeta.md"]);
    assert!(shows(&harness.browser, "books"));
    assert!(shows(&harness.browser, "notes"));
    assert!(shows(&harness.browser, "alpha.md"));
    assert!(!shows(&harness.browser, "readme.txt"));
    assert!(!shows(&harness.browser, "inner.md"));
}

#[test]
fn folders_and_shelves_expand_and_collapse() {
    let (files, _) = shelf();
    let mut harness = listed(&files, &[]);
    let notes = files.path("books/notes");
    assert_eq!(
        clicked(&harness.browser, "notes"),
        [
            Message::Sidebar(SidebarMessage::Choose(TreeItem::Folder(notes.clone()))),
            Message::Sidebar(SidebarMessage::Expand(notes.clone()))
        ]
    );
    sidebar(&mut harness, SidebarMessage::Expand(notes.clone()));
    assert!(shows(&harness.browser, "inner.md"));
    assert!(shows(&harness.browser, "deep"));
    assert!(!shows(&harness.browser, "bottom.md"));
    sidebar(&mut harness, SidebarMessage::Expand(notes));
    assert!(!shows(&harness.browser, "inner.md"));
    let root = files.path("books");
    assert_eq!(
        clicked(&harness.browser, "books"),
        [Message::Sidebar(SidebarMessage::Shelf(root.clone()))]
    );
    sidebar(&mut harness, SidebarMessage::Shelf(root.clone()));
    assert!(!shows(&harness.browser, "alpha.md"));
    sidebar(&mut harness, SidebarMessage::Shelf(root));
    assert!(shows(&harness.browser, "alpha.md"));
}

#[test]
fn a_shelf_can_collapse_before_its_tree_is_listed() {
    let (files, _) = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    assert!(
        harness
            .browser
            .sidebar
            .tree(&library_id(&harness, "books"))
            .is_none()
    );
    let root = files.path("books");
    assert_eq!(
        clicked(&harness.browser, "books"),
        [Message::Sidebar(SidebarMessage::Shelf(root.clone()))]
    );
    sidebar(&mut harness, SidebarMessage::Shelf(root.clone()));
    assert!(!harness.browser.sidebar.is_shelf_open(&root));
}

#[test]
fn clicking_a_document_opens_it_like_a_bookmark() {
    let (files, paths) = shelf();
    let [zeta, alpha, inner, _] = paths.as_slice() else {
        unreachable!()
    };
    let mut harness = listed(&files, &[]);
    assert_eq!(
        clicked(&harness.browser, "alpha.md"),
        [
            Message::Sidebar(SidebarMessage::Choose(TreeItem::Document(alpha.clone()))),
            Message::Sidebar(SidebarMessage::Open(alpha.clone()))
        ]
    );
    sidebar(&mut harness, SidebarMessage::Open(alpha.clone()));
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.active_path(), *alpha);
    sidebar(&mut harness, SidebarMessage::Open(zeta.clone()));
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.active_path(), *zeta);
    harness.send(Message::NewTab);
    sidebar(&mut harness, SidebarMessage::Open(inner.clone()));
    assert_eq!(harness.browser.tabs.len(), 2);
    assert_eq!(harness.active_path(), *inner);
    sidebar(&mut harness, SidebarMessage::Open(zeta.clone()));
    assert_eq!(harness.browser.tabs.len(), 2);
    assert_eq!(harness.active_path(), *zeta);
    assert_eq!(harness.browser.tabs[0].path(), zeta);
}

#[test]
fn ctrl_or_middle_click_opens_documents_in_the_background() {
    let (files, paths) = shelf();
    let mut harness = listed(&files, &paths[..1]);
    sidebar(
        &mut harness,
        SidebarMessage::OpenInBackground(paths[1].clone()),
    );
    assert_eq!(harness.browser.tabs.len(), 2);
    assert_eq!(harness.active_path(), paths[0]);
    assert!(harness.status().starts_with("已在背景分頁開啟"));
    sidebar(
        &mut harness,
        SidebarMessage::OpenInBackground(paths[1].clone()),
    );
    assert_eq!(harness.browser.tabs.len(), 2);
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    sidebar(&mut harness, SidebarMessage::Open(paths[2].clone()));
    assert_eq!(harness.browser.tabs.len(), 3);
    assert_eq!(harness.active_path(), paths[0]);
}

#[test]
fn the_current_document_is_revealed_in_its_folders() {
    let (files, paths) = shelf();
    let bottom = paths[3].clone();
    let mut harness = listed(&files, std::slice::from_ref(&bottom));
    let sidebar_state = &harness.browser.sidebar;
    assert!(sidebar_state.is_folder_open(&files.path("books/notes")));
    assert!(sidebar_state.is_folder_open(&files.path("books/notes/deep")));
    assert!(shows(&harness.browser, "bottom.md"));
    let root = files.path("books");
    sidebar(&mut harness, SidebarMessage::Shelf(root.clone()));
    assert!(!harness.browser.sidebar.is_shelf_open(&root));
    sidebar(&mut harness, SidebarMessage::Open(paths[1].clone()));
    assert!(harness.browser.sidebar.is_shelf_open(&root));
}

#[test]
fn new_documents_appear_when_the_library_is_updated() {
    let (files, _) = shelf();
    let mut harness = listed(&files, &[]);
    files.write("books/later.md", "# 新來的\n");
    index(&harness);
    let id = library_id(&harness, "books");
    let ready = Status::Ready {
        count: 5,
        archived: 0,
        rebuilt: false,
    };
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
    let names: Vec<String> = tree(&harness)
        .documents
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert_eq!(names, ["alpha.md", "later.md", "zeta.md"]);
    assert!(shows(&harness.browser, "later.md"));
}

#[test]
fn without_libraries_the_sidebar_offers_to_add_one() {
    let files = Files::new();
    let harness = with_libraries(&files, &[], &[]);
    assert!(shows(
        &harness.browser,
        "還沒有書庫。新增書庫後，這裡會列出其中的 Markdown 文件。"
    ));
    assert_eq!(
        clicked(&harness.browser, "新增書庫…"),
        [Message::Library(LibraryMessage::Add)]
    );
}

#[test]
fn the_sidebar_can_be_hidden_and_comes_back_after_a_restart() {
    let (files, _) = shelf();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let mut first = Harness::with_stores(&[], &drafts, Some(&session));
    assert!(
        click_icon(&first.browser, Icon::SidebarOpen)
            .contains(&Message::Sidebar(SidebarMessage::Toggle))
    );
    let notes = files.path("books/notes");
    let root = files.path("books");
    sidebar(&mut first, SidebarMessage::Expand(notes.clone()));
    sidebar(&mut first, SidebarMessage::Shelf(root.clone()));
    sidebar(&mut first, SidebarMessage::Toggle);
    assert!(!first.browser.sidebar.is_shown());
    let saved = first.browser.snapshot().sidebar;
    assert!(saved.hidden);
    assert_eq!(saved.expanded, std::slice::from_ref(&notes));
    assert_eq!(saved.collapsed, std::slice::from_ref(&root));
    first.send(Message::CloseRequested);
    drop(first);
    let second = Harness::with_stores(&[], &drafts, Some(&session));
    let restored = &second.browser.sidebar;
    assert!(!restored.is_shown());
    assert!(restored.is_folder_open(&notes));
    assert!(!restored.is_shelf_open(&root));
}

fn index_updated(harness: &mut Harness) {
    let id = library_id(harness, "books");
    let ready = Status::Ready {
        count: 4,
        archived: 0,
        rebuilt: false,
    };
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
}

#[test]
fn collapsed_folders_stay_collapsed_when_the_tree_is_listed_again() {
    let (files, paths) = shelf();
    let mut harness = listed(&files, &paths[3..]);
    let notes = files.path("books/notes");
    let root = files.path("books");
    assert!(harness.browser.sidebar.is_folder_open(&notes));
    sidebar(&mut harness, SidebarMessage::Expand(notes.clone()));
    index_updated(&mut harness);
    harness.send(Message::Reload);
    assert!(!harness.browser.sidebar.is_folder_open(&notes));
    sidebar(&mut harness, SidebarMessage::Shelf(root.clone()));
    index_updated(&mut harness);
    harness.send(Message::Reload);
    assert!(!harness.browser.sidebar.is_shelf_open(&root));
}

#[test]
fn switching_to_another_document_reveals_it_again() {
    let (files, paths) = shelf();
    let bottom = paths[3].clone();
    let alpha = paths[1].clone();
    let mut harness = listed(&files, &[bottom.clone(), alpha.clone()]);
    assert_eq!(harness.active_path(), bottom);
    let notes = files.path("books/notes");
    sidebar(&mut harness, SidebarMessage::Expand(notes.clone()));
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.active_path(), alpha);
    assert!(!harness.browser.sidebar.is_folder_open(&notes));
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.active_path(), bottom);
    assert!(harness.browser.sidebar.is_folder_open(&notes));
    assert!(shows(&harness.browser, "bottom.md"));
}

#[test]
fn coming_back_to_the_same_document_keeps_folders_collapsed() {
    let (files, paths) = shelf();
    let mut harness = listed(&files, &paths[3..]);
    let notes = files.path("books/notes");
    sidebar(&mut harness, SidebarMessage::Expand(notes.clone()));
    harness.send(Message::NewTab);
    assert!(harness.browser.active_document().is_none());
    harness.send(Message::CycleTab { forward: true });
    assert_eq!(harness.active_path(), paths[3]);
    assert!(!harness.browser.sidebar.is_folder_open(&notes));
}

#[test]
fn a_document_opened_before_the_tree_arrives_is_revealed_when_it_does() {
    let (files, paths) = shelf();
    let mut harness = with_libraries(&files, &paths[3..], &["books"]);
    let notes = files.path("books/notes");
    assert!(!harness.browser.sidebar.is_folder_open(&notes));
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    assert!(harness.browser.sidebar.is_folder_open(&notes));
    assert!(
        harness
            .browser
            .sidebar
            .is_folder_open(&files.path("books/notes/deep"))
    );
    sidebar(&mut harness, SidebarMessage::Expand(notes.clone()));
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    assert!(!harness.browser.sidebar.is_folder_open(&notes));
}
