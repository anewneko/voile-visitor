use std::fs;
use std::path::PathBuf;

use iced::Settings;
use iced_test::simulator::Simulator;
use voile_core::library::{LibraryId, Registry};

use super::harness::{Files, Harness};
use crate::browser::library::{Libraries, LibraryMessage, Status};
use crate::browser::menu::MenuMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::{Browser, Message};
use crate::render::DEFAULT_FONT;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

fn with_registry(files: &Files, paths: &[PathBuf]) -> Harness {
    let mut harness = Harness::new(paths);
    let registry = Registry::load(&files.path("config")).unwrap();
    harness.browser.libraries = Libraries::new(registry);
    harness
}

fn add(harness: &mut Harness, root: PathBuf) -> LibraryId {
    let name = root.file_name().unwrap().to_owned();
    harness.send(library(LibraryMessage::Chosen(Some(root))));
    let entries = harness.browser.libraries.entries();
    let entry = entries.iter().find(|entry| entry.root().ends_with(&name));
    entry.expect("已登錄").id().clone()
}

fn report(harness: &mut Harness, id: &LibraryId, status: Status) {
    harness.send(library(LibraryMessage::Worker(id.clone(), status)));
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

fn labels(harness: &Harness) -> Vec<String> {
    let browser = &harness.browser;
    browser
        .tabs
        .iter()
        .map(|tab| browser.marked_label(tab))
        .collect()
}

#[test]
fn the_entry_opens_a_single_library_tab_and_switches_back_to_it() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[a]);
    let open = library(LibraryMessage::Open);
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    harness.send(Message::Menu(MenuMessage::Open));
    assert!(
        clicked(&harness.browser, "書庫")
            .contains(&Message::Menu(MenuMessage::Pick(Box::new(open.clone()))))
    );
    harness.send(Message::Menu(MenuMessage::Close));
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    harness.send(open.clone());
    assert!(harness.active().is_library());
    assert_eq!(labels(&harness), ["a.md", "書庫"]);
    assert_eq!(harness.browser.title(), "書庫 — Voile Visitor");
    harness.send(Message::TabPressed(harness.browser.tabs[0].id));
    harness.send(open);
    assert_eq!(harness.browser.tabs.len(), 2);
    assert!(harness.active().is_library());
    harness.send(Message::CloseActiveTab);
    assert_eq!(labels(&harness), ["a.md"]);
}

#[test]
fn each_library_shows_its_name_root_count_and_state() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    files.write("notes/b.md", "# 乙\n");
    let mut harness = with_registry(&files, &[]);
    let books = add(&mut harness, files.path("books"));
    let notes = add(&mut harness, files.path("notes"));
    harness.send(library(LibraryMessage::Open));
    let browser = &harness.browser;
    assert!(shows(browser, "books"));
    assert!(shows(browser, &files.path("books").display().to_string()));
    assert!(shows(browser, "文件數尚未得知"));
    assert!(shows(browser, "準備中…"));

    report(
        &mut harness,
        &books,
        Status::Scanning { done: 3, total: 10 },
    );
    assert!(shows(&harness.browser, "掃描中 3／10"));
    let ready = Status::Ready {
        count: 5,
        archived: 0,
        rebuilt: false,
    };
    report(&mut harness, &books, ready);
    assert!(shows(&harness.browser, "文件 5 份"));
    assert!(shows(&harness.browser, "已就緒"));
    report(&mut harness, &books, Status::Scanning { done: 0, total: 1 });
    assert!(shows(&harness.browser, "文件 5 份"));

    let reason = "無法存取書庫 X：裝置未就緒".to_owned();
    let unavailable = Status::Unavailable { reason, count: 2 };
    report(&mut harness, &notes, unavailable);
    assert!(shows(&harness.browser, "文件 2 份"));
    assert!(shows(
        &harness.browser,
        "無法存取（保留上次的索引）：無法存取書庫 X：裝置未就緒"
    ));
}

#[test]
fn the_rows_and_the_add_button_send_their_messages() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_registry(&files, &[]);
    let id = add(&mut harness, files.path("books"));
    harness.send(library(LibraryMessage::Open));
    let browser = &harness.browser;
    let rescan = library(LibraryMessage::Rescan(id.clone()));
    assert!(clicked(browser, "重新掃描").contains(&rescan));
    let remove = library(LibraryMessage::Remove(id));
    assert!(clicked(browser, "移除").contains(&remove));
    assert!(clicked(browser, "新增書庫…").contains(&library(LibraryMessage::Add)));
    harness.send(remove);
    assert!(shows(
        &harness.browser,
        "還沒有書庫。按「新增書庫…」選一個資料夾。"
    ));
    assert!(files.path("books/a.md").exists());
}

#[test]
fn overlapping_folders_are_explained_on_the_page() {
    let files = Files::new();
    files.write("books/inner/a.md", "# 甲\n");
    let mut harness = with_registry(&files, &[]);
    add(&mut harness, files.path("books/inner"));
    harness.send(library(LibraryMessage::Open));
    harness.send(library(LibraryMessage::Chosen(Some(files.path("books")))));
    let problem = harness.browser.libraries.problem().unwrap().to_owned();
    assert!(problem.contains("已登錄的書庫「inner」"), "{problem}");
    assert!(shows(&harness.browser, &problem));
}

#[test]
fn document_actions_are_disabled_on_the_library_tab() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n\n[乙](b.md)\n");
    files.write("b.md", "# 乙\n");
    let mut harness = Harness::new(&[a]);
    harness.send(Message::Page(crate::render::Message::LinkClicked(
        "b.md".to_owned(),
    )));
    harness.send(library(LibraryMessage::Open));
    assert_eq!(clicked(&harness.browser, "←"), []);
    assert!(!shows(&harness.browser, "鎖定編輯"));
    harness.send(Message::Menu(MenuMessage::Open));
    for label in ["重新載入", "存檔", "改名／移動…"] {
        assert_eq!(clicked(&harness.browser, label), [], "{label}");
    }
    harness.send(Message::Menu(MenuMessage::Close));
    for message in [
        Message::Back,
        Message::Reload,
        Message::Save,
        Message::ToggleLock,
    ] {
        harness.send(message);
        assert!(harness.active().is_library());
        assert!(!harness.active().locked);
    }
    assert_eq!(labels(&harness), ["b.md", "書庫"]);
}

#[test]
fn a_path_typed_on_the_library_tab_opens_in_a_new_tab() {
    let files = Files::new();
    let a = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[]);
    harness.send(library(LibraryMessage::Open));
    assert_eq!(harness.browser.address, "");
    harness.send(Message::AddressChanged(a.display().to_string()));
    harness.send(Message::AddressSubmitted);
    assert_eq!(labels(&harness), ["書庫", "a.md"]);
    assert_eq!(harness.active_path(), a);
    harness.send(library(LibraryMessage::Open));
    harness.send(Message::AddressChanged("#甲".to_owned()));
    harness.send(Message::AddressSubmitted);
    assert_eq!(labels(&harness), ["書庫", "a.md"]);
    assert!(harness.active().is_library());
}

#[test]
fn the_library_tab_comes_back_after_a_restart() {
    let files = Files::new();
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let paths = vec![files.write("a.md", "# 甲\n"), files.write("b.md", "# 乙\n")];
    let mut first = Harness::with_stores(&paths, &drafts, Some(&session));
    first.send(Message::TabPressed(first.browser.tabs[0].id));
    first.send(library(LibraryMessage::Open));
    first.send(Message::CloseRequested);
    drop(first);
    let text = fs::read_to_string(&session).unwrap();
    assert!(text.contains("\"library\""), "{text}");

    let mut second = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(labels(&second), ["a.md", "書庫", "b.md"]);
    assert!(second.active().is_library());
    second.send(Message::TabPressed(second.browser.tabs[2].id));
    second.send(Message::CloseRequested);
    drop(second);

    let mut third = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(labels(&third), ["a.md", "書庫", "b.md"]);
    assert_eq!(third.active_path(), paths[1]);
    third.send(Message::TabPressed(third.browser.tabs[1].id));
    third.send(Message::CloseActiveTab);
    third.send(Message::CloseRequested);
    let text = fs::read_to_string(&session).unwrap();
    assert!(!text.contains("library"), "{text}");
}

#[test]
fn the_welcome_page_summarises_libraries_and_offers_to_manage_them() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut harness = with_registry(&files, &[]);
    assert!(shows(
        &harness.browser,
        "還沒有書庫。登錄資料夾後，其中的文件會建立索引。"
    ));
    let id = add(&mut harness, files.path("books"));
    let ready = Status::Ready {
        count: 1,
        archived: 0,
        rebuilt: false,
    };
    report(&mut harness, &id, ready);
    assert!(shows(&harness.browser, "books"));
    assert!(shows(&harness.browser, "文件 1 份　已就緒"));
    let open = library(LibraryMessage::Open);
    assert!(clicked(&harness.browser, "管理書庫…").contains(&open));
    let reason = "裝置未就緒".to_owned();
    report(&mut harness, &id, Status::Unavailable { reason, count: 1 });
    assert!(shows(&harness.browser, "文件 1 份　無法存取"));
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app library_snapshots -- --ignored --nocapture"]
fn library_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpa-snapshots");
    let _ = fs::remove_dir_all(&dir);
    let files = Files::new();
    for name in [
        "筆記/a.md",
        "專案文件/b.md",
        "外接硬碟/c.md",
        "筆記/子資料夾/d.md",
    ] {
        files.write(name, "# 文件\n");
    }
    let mut harness = with_registry(&files, &[]);
    let notes = add(&mut harness, files.path("筆記"));
    let project = add(&mut harness, files.path("專案文件"));
    let external = add(&mut harness, files.path("外接硬碟"));
    let ready = Status::Ready {
        count: 1284,
        archived: 0,
        rebuilt: false,
    };
    report(&mut harness, &notes, ready);
    report(
        &mut harness,
        &project,
        Status::Scanning {
            done: 37,
            total: 412,
        },
    );
    let reason = "無法存取書庫 E:\\外接硬碟：裝置尚未就緒。 (os error 21)".to_owned();
    report(
        &mut harness,
        &external,
        Status::Unavailable { reason, count: 96 },
    );
    snap(&mut harness, &dir, "welcome");
    harness.send(library(LibraryMessage::Open));
    harness.send(library(LibraryMessage::Chosen(Some(
        files.path("筆記/子資料夾"),
    ))));
    harness.browser.status = None;
    snap(&mut harness, &dir, "library");
    eprintln!("截圖：{}", dir.display());
}

fn snap(harness: &mut Harness, dir: &std::path::Path, name: &str) {
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        let browser: &Browser = &harness.browser;
        let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
        let snapshot = ui.snapshot(&browser.theme()).expect("可截圖");
        let theme = if dark { "dark" } else { "light" };
        let file = dir.join(format!("{name}-{theme}.png"));
        assert!(snapshot.matches_image(file).expect("可寫入"));
    }
}
