use std::fs;
use std::path::{Path, PathBuf};

use iced::keyboard::key::Named;
use voile_core::draft::{ContentHash, Draft};
use voile_core::link::HistoryEntry;

use super::harness::{Files, Harness};
use super::menu_keys::press;
use super::search::with_libraries;
use super::tree_menu::{pick, refresh, right_click, shows};
use crate::browser::bookmarks::BookmarkMessage;
use crate::browser::dialog::Dialog;
use crate::browser::rename::{RenameForm, RenameMessage, Stage};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::{Go, Message};

pub(super) fn library(open: &[&str]) -> (Files, Harness) {
    let files = Files::new();
    files.write("books/a.md", "# 甲\r\n");
    files.write("books/b.md", "[甲](a.md) [丙](notes/c.md)\r\n\r\n尾");
    files.write("books/lone.md", "# 獨\n");
    files.write("books/notes/c.md", "# 丙\r\n\r\n[丁](sub/d.md)\r\n");
    files.write("books/notes/sub/d.md", "# 丁\n");
    files.write("books/notes/p.png", "PNG");
    let open: Vec<PathBuf> = open.iter().map(|path| files.path(path)).collect();
    let mut harness = with_libraries(&files, &open, &["books"]);
    refresh(&mut harness);
    (files, harness)
}

pub(super) fn rename(message: RenameMessage) -> Message {
    Message::Rename(message)
}

fn form(harness: &Harness) -> &RenameForm {
    match &harness.browser.dialog {
        Some(Dialog::Rename(form)) => form,
        other => panic!("應該開了重新命名的彈窗：{other:?}"),
    }
}

fn ask(harness: &mut Harness, item: TreeItem) {
    harness.send(rename(RenameMessage::Ask(item)));
}

fn submit(harness: &mut Harness, name: &str) {
    harness.send(rename(RenameMessage::Name(name.to_owned())));
    harness.send(rename(RenameMessage::Submit));
}

fn problem(harness: &Harness) -> String {
    let problem = form(harness).problem.as_ref();
    problem.map_or_else(String::new, ToString::to_string)
}

fn document(path: &Path) -> TreeItem {
    TreeItem::Document(path.to_path_buf())
}

#[test]
fn an_unopened_document_without_links_is_renamed_at_once() {
    let (files, mut harness) = library(&[]);
    right_click(&mut harness, "lone.md");
    pick(&mut harness, "重新命名…");
    assert_eq!(form(&harness).name, "lone.md");
    super::create::type_text(&mut harness, "新");
    assert_eq!(form(&harness).name, "新.md", "檔名主體應該預先選取");
    press(&mut harness, Named::Enter);
    assert_eq!(harness.browser.dialog, None);
    assert!(!files.path("books/lone.md").exists());
    assert!(files.path("books/新.md").exists());
    assert!(shows(&harness.browser, "新.md"));
    assert!(!shows(&harness.browser, "lone.md"));
}

#[test]
fn links_are_listed_first_and_tabs_history_and_bookmarks_follow() {
    let (files, mut harness) = library(&["books/a.md", "books/lone.md"]);
    let (a, z) = (files.path("books/a.md"), files.path("books/z.md"));
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    let lone = files.path("books/lone.md");
    harness.send(Message::CycleTab { forward: true });
    harness.send(Message::Go(Go::Push(HistoryEntry::new(a.clone(), None))));
    harness.send(Message::Go(Go::Push(HistoryEntry::new(lone.clone(), None))));
    ask(&mut harness, document(&a));
    submit(&mut harness, "z");
    assert!(matches!(form(&harness).stage, Stage::Confirming(_)));
    assert!(shows(&harness.browser, "會更新 1 份文件中的 1 個連結。"));
    assert!(a.exists());
    harness.send(rename(RenameMessage::Confirm));
    assert_eq!(harness.browser.dialog, None);
    let linking = fs::read_to_string(files.path("books/b.md")).unwrap();
    assert_eq!(linking, "[甲](z.md) [丙](notes/c.md)\r\n\r\n尾");
    assert_eq!(harness.tab_paths(), [z.clone(), lone]);
    assert!(harness.browser.bookmarks.list.contains(&z));
    assert!(!harness.browser.bookmarks.list.contains(&a));
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), z);
    assert_eq!(harness.loaded().document.source(), "# 甲\r\n");
}

#[test]
fn bad_taken_and_unchanged_names_are_explained_and_nothing_moves() {
    let (files, mut harness) = library(&[]);
    let a = files.path("books/a.md");
    ask(&mut harness, document(&a));
    for (name, reason) in [
        ("x/y", "不能輸入路徑"),
        ("", "請輸入名稱"),
        ("b", "已經存在"),
        ("a", "和目前的名稱相同"),
    ] {
        submit(&mut harness, name);
        assert!(problem(&harness).contains(reason), "{}", problem(&harness));
        assert!(a.exists());
    }
    submit(&mut harness, "A.md");
    harness.send(rename(RenameMessage::Confirm));
    let names: Vec<_> = fs::read_dir(files.path("books"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(names.contains(&"A.md".into()), "{names:?}");
}

#[test]
fn unsaved_changes_and_drafts_refuse_documents_and_folders() {
    let (files, mut harness) = library(&["books/notes/sub/d.md"]);
    harness.type_at_start(0, "新");
    let folder = TreeItem::Folder(files.path("books/notes"));
    for item in [
        document(&files.path("books/notes/sub/d.md")),
        folder.clone(),
    ] {
        ask(&mut harness, item);
        assert_eq!(harness.browser.dialog, None);
        let refused = "「d.md」有未存的變更，請先儲存或捨棄後再重新命名";
        assert_eq!(harness.status(), refused);
    }
    let (files, mut harness) = library(&[]);
    let b = files.path("books/b.md");
    let base = ContentHash::of(fs::read(&b).unwrap());
    let draft = Draft::new(b, base, "草稿".to_owned());
    harness.store().save(&draft).unwrap();
    ask(&mut harness, TreeItem::Folder(files.path("books/notes")));
    submit(&mut harness, "x");
    assert!(problem(&harness).contains("b.md 有未存的草稿"));
    assert!(files.path("books/notes/c.md").exists());
}

#[test]
fn a_folder_takes_its_tabs_links_and_open_state_along() {
    let (files, mut harness) = library(&["books/notes/sub/d.md", "books/lone.md"]);
    for folder in ["books/notes", "books/notes/sub"] {
        let folder = files.path(folder);
        if !harness.browser.sidebar.is_folder_open(&folder) {
            harness.send(Message::Sidebar(SidebarMessage::Expand(folder)));
        }
    }
    harness.send(Message::Bookmarks(BookmarkMessage::Toggle));
    right_click(&mut harness, "notes");
    pick(&mut harness, "重新命名…");
    submit(&mut harness, "papers");
    assert!(shows(&harness.browser, "會更新 1 份文件中的 1 個連結。"));
    harness.send(rename(RenameMessage::Confirm));
    assert_eq!(harness.browser.dialog, None, "{}", harness.status());
    assert!(!files.path("books/notes").exists());
    let d = files.path("books/papers/sub/d.md");
    assert_eq!(
        harness.tab_paths(),
        [d.clone(), files.path("books/lone.md")]
    );
    assert!(harness.browser.bookmarks.list.contains(&d));
    let linking = fs::read_to_string(files.path("books/b.md")).unwrap();
    assert_eq!(linking, "[甲](a.md) [丙](papers/c.md)\r\n\r\n尾");
    let inside = fs::read_to_string(files.path("books/papers/c.md")).unwrap();
    assert_eq!(inside, "# 丙\r\n\r\n[丁](sub/d.md)\r\n");
    for folder in ["books/papers", "books/papers/sub"] {
        assert!(harness.browser.sidebar.is_folder_open(&files.path(folder)));
    }
    assert!(shows(&harness.browser, "papers"));
    assert!(harness.status().starts_with("資料夾已改名為 papers"));
}
