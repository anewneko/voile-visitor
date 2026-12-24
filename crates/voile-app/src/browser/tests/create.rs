use std::path::{Path, PathBuf};
use std::{fs, io};

use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced::mouse;
use iced_test::simulator::Simulator;
use voile_core::draft::{ContentHash, Draft};

use super::completion::key;
use super::harness::{Files, Harness};
use super::menu_keys::press;
use super::search::{index, library_id, settings, with_libraries};
use crate::browser::create::{CreateMessage, NewKind};
use crate::browser::dialog::Dialog;
use crate::browser::library::{LibraryMessage, Status};
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::split::SplitMessage;
use crate::browser::watching::Event;
use crate::browser::{Browser, Message};
use crate::conflict::Prompt;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn create(message: CreateMessage) -> Message {
    Message::Create(message)
}

fn choose(harness: &mut Harness, path: &Path) {
    harness.send(create(CreateMessage::Chosen(Some(path.to_path_buf()))));
}

pub(super) fn ask(harness: &mut Harness, kind: NewKind, folder: PathBuf) {
    harness.send(create(CreateMessage::Ask(kind, folder)));
}

pub(super) fn type_text(harness: &mut Harness, text: &str) {
    for c in text.chars() {
        let c = c.to_string();
        let event = key(
            Key::Character(c.as_str().into()),
            Some(&c),
            Modifiers::empty(),
        );
        harness.interact(&[event], mouse::Cursor::Unavailable);
    }
}

pub(super) fn problem(harness: &Harness) -> Option<String> {
    match &harness.browser.dialog {
        Some(Dialog::Create(form)) => form.problem.as_ref().map(ToString::to_string),
        other => panic!("應該還開著新增的彈窗：{other:?}"),
    }
}

fn typed_name(harness: &Harness) -> &str {
    match &harness.browser.dialog {
        Some(Dialog::Create(form)) => &form.name,
        other => panic!("應該還開著新增的彈窗：{other:?}"),
    }
}

fn clicked(browser: &Browser, label: &str) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    let _ = ui
        .click(label)
        .unwrap_or_else(|_| panic!("找得到「{label}」"));
    ui.into_messages().collect()
}

fn source(harness: &Harness) -> &str {
    harness.loaded().document.source()
}

fn updated(harness: &mut Harness, library: &str) {
    index(harness);
    let ready = Status::Ready {
        count: 1,
        archived: 0,
        rebuilt: false,
    };
    let id = library_id(harness, library);
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
}

#[test]
fn ctrl_n_and_the_welcome_button_ask_where_to_save() {
    let ctrl_n = key(Key::Character("n".into()), None, Modifiers::CTRL);
    let heard = super::super::input::to_message(
        ctrl_n,
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
    );
    let asks = create(CreateMessage::Choose);
    assert_eq!(heard, Some(Message::Shortcut(Box::new(asks.clone()))));
    let mut harness = Harness::new(&[]);
    assert_eq!(
        clicked(&harness.browser, "新增檔案…"),
        std::slice::from_ref(&asks)
    );
    harness.send(Message::NewTab);
    assert!(clicked(&harness.browser, "新增檔案…").contains(&asks));
}

#[test]
fn a_chosen_file_opens_in_the_new_tab_ready_for_typing() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::NewTab);
    choose(&mut harness, &files.path("新的"));
    let path = files.path("新的.md");
    assert_eq!(harness.tab_paths(), [a, path.clone()]);
    assert_eq!(harness.active_path(), path);
    assert_eq!(fs::read(&path).unwrap(), b"");
    assert!(harness.status().starts_with("已新增："));
    type_text(&mut harness, "abc");
    assert_eq!(source(&harness), "abc");
    assert_eq!(fs::read(&path).unwrap(), b"");
    harness.send(Message::Save);
    assert_eq!(fs::read_to_string(&path).unwrap(), "abc");
}

#[test]
fn a_chosen_file_opens_without_any_tab_or_in_the_current_one() {
    let files = Files::new();
    let mut harness = Harness::new(&[]);
    choose(&mut harness, &files.path("一.md"));
    assert_eq!(harness.tab_paths(), [files.path("一.md")]);
    type_text(&mut harness, "x");
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    choose(&mut harness, &files.path("二.md"));
    assert_eq!(harness.tab_paths(), [files.path("二.md")]);
    type_text(&mut harness, "y");
    assert_eq!(source(&harness), "y");
    harness.send(Message::Back);
    assert_eq!(harness.active_path(), files.path("一.md"));
    assert_eq!(source(&harness), "x");
    assert!(harness.active().is_modified());
}

#[test]
fn choosing_an_existing_file_leaves_it_alone_and_says_why() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let b = files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    choose(&mut harness, &b);
    assert_eq!(harness.active_path(), a);
    assert_eq!(fs::read_to_string(&b).unwrap(), "# 乙\n");
    assert!(harness.status().contains("「b.md」已經存在"));
    choose(&mut harness, &files.path(".隱藏.md"));
    assert!(harness.status().contains("不能以「.」開頭"));
    harness.send(create(CreateMessage::Chosen(None)));
    assert_eq!(harness.browser.tabs.len(), 1);
}

#[test]
fn a_named_document_is_created_in_its_folder_and_edited() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n");
    files.write("books/notes/b.md", "# 乙\n");
    let mut harness = with_libraries(&files, std::slice::from_ref(&a), &["books"]);
    ask(&mut harness, NewKind::Document, files.path("books/notes"));
    type_text(&mut harness, "idea");
    assert_eq!(typed_name(&harness), "idea");
    press(&mut harness, Named::Enter);
    assert_eq!(harness.browser.dialog, None);
    let path = files.path("books/notes/idea.md");
    assert_eq!(harness.tab_paths(), std::slice::from_ref(&path));
    type_text(&mut harness, "hi");
    assert_eq!(source(&harness), "hi");
    let notes = files.path("books/notes");
    updated(&mut harness, "books");
    assert!(harness.browser.sidebar.is_folder_open(&notes));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    assert!(ui.find("idea.md").is_ok());
    drop(ui);
    let _ = harness.current_tree_row();
}

#[test]
fn problems_are_explained_and_the_typed_name_stays() {
    let files = Files::new();
    let existing = files.write("books/a.md", "# 甲\n");
    let mut harness = Harness::new(&[]);
    ask(&mut harness, NewKind::Document, files.path("books"));
    press(&mut harness, Named::Enter);
    assert_eq!(problem(&harness).as_deref(), Some("請輸入名稱"));
    type_text(&mut harness, "a");
    assert_eq!(problem(&harness), None);
    harness.send(create(CreateMessage::Submit));
    assert!(problem(&harness).unwrap().contains("「a.md」已經存在"));
    assert_eq!(typed_name(&harness), "a");
    type_text(&mut harness, "?");
    press(&mut harness, Named::Enter);
    assert!(problem(&harness).unwrap().contains("不能包含「?」"));
    assert_eq!(typed_name(&harness), "a?");
    assert_eq!(fs::read_to_string(&existing).unwrap(), "# 甲\n");
    assert_eq!(fs::read_dir(files.path("books")).unwrap().count(), 1);
    assert_eq!(harness.browser.tabs.len(), 0);
}

#[test]
fn escape_and_cancel_create_nothing_and_ctrl_n_waits_for_the_dialog() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = Harness::new(&[]);
    ask(&mut harness, NewKind::Document, files.path("books"));
    type_text(&mut harness, "b");
    let shown = harness.browser.dialog.clone();
    harness.send(Message::Shortcut(Box::new(create(CreateMessage::Choose))));
    assert_eq!(harness.browser.dialog, shown);
    assert_eq!(clicked(&harness.browser, "取消"), [Message::CloseDialog]);
    assert_eq!(
        clicked(&harness.browser, "建立"),
        [create(CreateMessage::Submit)]
    );
    press(&mut harness, Named::Escape);
    assert_eq!(harness.browser.dialog, None);
    assert!(!files.path("books/b.md").exists());
}

#[test]
fn an_older_draft_of_the_same_path_is_restored_or_asked_about() {
    let files = Files::new();
    let mut harness = Harness::new(&[]);
    let draft = |name: &str, base: &str| {
        let path = files.path(name);
        Draft::new(path, ContentHash::of(base), "舊草稿\n".to_owned())
    };
    harness.store().save(&draft("a.md", "")).unwrap();
    harness
        .store()
        .save(&draft("b.md", "以前的內容\n"))
        .unwrap();
    choose(&mut harness, &files.path("a.md"));
    assert_eq!(source(&harness), "舊草稿\n");
    assert!(harness.status().starts_with("已還原上次未存的變更"));
    assert!(harness.loaded().editor.is_editing());
    choose(&mut harness, &files.path("b.md"));
    assert!(matches!(
        harness.prompt(),
        Some(Prompt::DraftConflict { .. })
    ));
    assert!(!harness.loaded().editor.is_editing());
    let kept = harness.store().load(&files.path("b.md")).unwrap();
    assert_eq!(kept.unwrap().text, "舊草稿\n");
}

#[test]
fn watching_a_new_file_never_asks_about_outside_changes() {
    let files = Files::new();
    let mut harness = Harness::new(&[]);
    let path = files.path("a.md");
    choose(&mut harness, &path);
    type_text(&mut harness, "ab");
    harness.send(Message::Watch(Event::Changed(vec![path])));
    assert_eq!(harness.prompt(), None);
    assert_eq!(source(&harness), "ab");
    assert!(harness.loaded().editor.is_editing());
}

#[test]
fn a_missing_page_of_the_same_path_is_reused() {
    let files = Files::new();
    let gone = files.path("gone.md");
    let other = files.write("other.md", "# 別的\n");
    let mut harness = Harness::new(&[gone.clone(), other]);
    assert_eq!(harness.browser.tabs.len(), 2);
    harness.send(Message::CycleTab { forward: true });
    choose(&mut harness, &gone);
    assert_eq!(harness.browser.tabs.len(), 2);
    assert_eq!(harness.active_path(), gone);
    type_text(&mut harness, "z");
    assert_eq!(source(&harness), "z");
}

#[test]
fn a_locked_tab_opens_the_new_file_but_stays_locked() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[a]);
    harness.send(Message::ToggleLock);
    choose(&mut harness, &files.path("b.md"));
    assert_eq!(harness.active_path(), files.path("b.md"));
    assert!(!harness.loaded().editor.is_editing());
    assert!(harness.status().contains("已鎖定編輯"));
}

#[test]
fn the_focused_side_takes_the_new_file_when_two_are_shown() {
    let files = Files::new();
    let paths = [files.write("a.md", "# 甲\n"), files.write("b.md", "# 乙\n")];
    let mut harness = Harness::new(&paths);
    harness.send(Message::Split(SplitMessage::Toggle));
    let replaced = harness.active_path();
    choose(&mut harness, &files.path("c.md"));
    assert_eq!(harness.active_path(), files.path("c.md"));
    assert!(!harness.tab_paths().contains(&replaced));
    type_text(&mut harness, "c");
    assert_eq!(source(&harness), "c");
}

#[test]
fn the_save_dialog_starts_next_to_the_document_or_in_a_usable_library() {
    let files = Files::new();
    let a = files.write("docs/a.md", "# 甲\n");
    files.write("first/x.md", "# 一\n");
    files.write("second/y.md", "# 二\n");
    let mut harness = with_libraries(&files, &[a], &["first", "second"]);
    let folder = |harness: &Harness| harness.browser.new_file_folder();
    assert_eq!(folder(&harness), Some(files.path("docs")));
    harness.send(Message::NewTab);
    assert_eq!(folder(&harness), Some(files.path("first")));
    let away = Status::Unavailable {
        error: io::Error::other("拔掉了").into(),
        count: 1,
    };
    let id = library_id(&harness, "first");
    harness.send(Message::Library(LibraryMessage::Worker(id, away)));
    assert_eq!(folder(&harness), Some(files.path("second")));
    assert_eq!(Harness::new(&[]).browser.new_file_folder(), None);
}

#[test]
fn a_file_chosen_while_a_dialog_is_open_closes_it() {
    let files = Files::new();
    let mut harness = Harness::new(&[]);
    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    choose(&mut harness, &files.path("a.md"));
    assert_eq!(harness.browser.dialog, None);
    type_text(&mut harness, "a");
    assert_eq!(source(&harness), "a");
}
