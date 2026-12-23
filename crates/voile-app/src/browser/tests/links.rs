use std::collections::HashSet;
use std::path::PathBuf;

use iced::Settings;
use iced::keyboard::Modifiers;
use iced_test::simulator::Simulator;
use voile_core::library::{Library, LibraryId, Registry};

use super::harness::{Files, Harness};
use super::icons::{icons, mentions};
use crate::browser::library::{Libraries, LibraryMessage, Status};
use crate::browser::links::LinkMessage;
use crate::browser::{Browser, Message};
use crate::editor;
use crate::render::DEFAULT_FONT;
use crate::theme::Icon;

const WINDOW: (f32, f32) = (1000.0, 700.0);

pub(super) fn in_library(files: &Files, open: &[PathBuf]) -> Harness {
    let mut registry = Registry::load(&files.path("config")).unwrap();
    let entry = registry.add(&files.path("books")).unwrap();
    let mut library = Library::open(&entry, &registry.index_file(&entry)).unwrap();
    library.scan(|_| {}).unwrap();
    drop(library);
    let mut harness = Harness::new(open);
    harness.browser.libraries = Libraries::new(registry);
    poke(&mut harness);
    harness
}

pub(super) fn poke(harness: &mut Harness) {
    harness.send(Message::ModifiersChanged(Modifiers::default()));
}

pub(super) fn index_changed(harness: &mut Harness) -> LibraryId {
    let id = harness.browser.libraries.entries()[0].id().clone();
    let registry = harness.browser.libraries.registry().unwrap().clone();
    let entry = registry.entries()[0].clone();
    let mut library = Library::open(&entry, &registry.index_file(&entry)).unwrap();
    library.scan(|_| {}).unwrap();
    drop(library);
    harness.send(Message::Library(LibraryMessage::Worker(
        id.clone(),
        Status::Ready {
            count: 0,
            archived: 0,
            rebuilt: false,
        },
    )));
    id
}

fn send(harness: &mut Harness, message: LinkMessage) {
    harness.send(Message::Links(message));
}

fn backlink_paths(harness: &Harness) -> Vec<String> {
    let id = harness.active().id;
    let shown = harness.browser.shown_backlinks(id).expect("已查詢");
    let list = shown
        .backlinks
        .as_ref()
        .unwrap()
        .as_ref()
        .expect("在書庫內");
    list.iter()
        .map(|backlink| format!("{}×{}", backlink.document.relative, backlink.count))
        .collect()
}

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn broken(harness: &Harness) -> HashSet<String> {
    harness.loaded().page.broken().clone()
}

fn set(items: &[&str]) -> HashSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn backlinks_list_the_documents_that_link_here() {
    let files = Files::new();
    let target = files.write("books/target.md", "# 目標\n\n## 安裝\n");
    files.write("books/b.md", "[一](target.md) [二](target.md#安裝)\n");
    files.write("books/a/c.md", "# 丙\n\n[到目標](../target.md)\n");
    files.write("books/d.md", "沒有連結\n");
    let mut harness = in_library(&files, &[target]);
    assert_eq!(backlink_paths(&harness), ["a/c.md×1", "b.md×2"]);
    assert!(shows(&harness.browser, "反向連結（2）"));
    let open = icons(&harness.browser, Icon::ChevronDown).len();
    let shut = icons(&harness.browser, Icon::ChevronRight).len();
    assert!(shows(&harness.browser, "丙"));
    send(&mut harness, LinkMessage::ToggleBacklinks);
    assert!(harness.browser.links.collapsed);
    assert!(shows(&harness.browser, "反向連結（2）"));
    assert_eq!(icons(&harness.browser, Icon::ChevronDown).len(), open - 1);
    assert_eq!(icons(&harness.browser, Icon::ChevronRight).len(), shut + 1);
    assert!(!shows(&harness.browser, "丙"));
    assert!(harness.browser.snapshot().backlinks_collapsed);
}

#[test]
fn a_document_nobody_links_to_says_so_and_outside_documents_show_nothing() {
    let files = Files::new();
    let lonely = files.write("books/lonely.md", "# 孤單\n");
    let outside = files.write("elsewhere/x.md", "# 外面\n");
    let mut harness = in_library(&files, &[lonely]);
    assert_eq!(backlink_paths(&harness), Vec::<String>::new());
    assert!(shows(&harness.browser, "沒有其他文件連到這裡。"));
    harness.send(Message::FilesChosen(vec![outside]));
    assert!(
        harness
            .browser
            .shown_backlinks(harness.active().id)
            .is_none()
    );
    assert!(!mentions(&harness.browser, "反向連結"));
}

#[test]
fn picking_a_backlink_opens_it_at_the_first_link_and_ctrl_opens_it_behind() {
    let files = Files::new();
    let target = files.write("books/target.md", "# 目標\n");
    let mut long = super::harness::long_document("長", &["中段"]);
    long.push_str("\n[到目標](target.md)\n");
    let source = files.write("books/long.md", &long);
    files.write("books/short.md", "[到目標](target.md)\n");
    let mut harness = in_library(&files, std::slice::from_ref(&target));
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    send(&mut harness, LinkMessage::Backlink(1));
    assert_eq!(harness.active_path(), target);
    assert_eq!(harness.browser.tabs.len(), 2);
    assert!(harness.status().starts_with("已在背景分頁開啟"));
    poke(&mut harness);
    send(&mut harness, LinkMessage::Backlink(0));
    assert_eq!(harness.active_path(), source);
    let last = harness.loaded().document.blocks().len() - 1;
    let position = harness.active().history.current().position.expect("有位置");
    assert_eq!(position.block, last);
    assert!(harness.active().history.can_go_back());
}

#[test]
fn broken_links_are_marked_and_rechecked_after_editing() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n\n## 安裝\n");
    let page = files.write(
        "books/page.md",
        "[好](a.md) [錨點好](a.md#安裝) [沒檔](gone.md) [沒標題](a.md#沒有) [自己](#不在)\n\n第二段\n",
    );
    let mut harness = in_library(&files, &[page]);
    assert_eq!(broken(&harness), set(&["gone.md", "a.md#沒有", "#不在"]));
    harness.type_at_start(1, "[新](new.md)");
    poke(&mut harness);
    assert!(!broken(&harness).contains("new.md"));
    harness.send(Message::Editor(editor::Message::Close));
    assert!(broken(&harness).contains("new.md"));
    files.write("books/gone.md", "# 回來了\n");
    index_changed(&mut harness);
    assert!(!broken(&harness).contains("gone.md"));
    assert!(broken(&harness).contains("new.md"));
}

#[test]
fn the_library_tab_lists_broken_links_and_opens_them() {
    let files = Files::new();
    files.write("books/a.md", "# 甲\n");
    let mut long = super::harness::long_document("長", &["中段"]);
    long.push_str("\n[斷](gone.md)\n");
    let source = files.write("books/long.md", &long);
    files.write("books/b.md", "[好](a.md) [沒標題](a.md#沒有)\n");
    let mut harness = in_library(&files, &[]);
    harness.send(Message::Library(LibraryMessage::Open));
    let id = index_changed(&mut harness);
    let list = harness
        .browser
        .broken_result(&id)
        .unwrap()
        .as_ref()
        .unwrap();
    let found: Vec<(String, String)> = list
        .iter()
        .map(|link| (link.relative.clone(), link.dest.clone()))
        .collect();
    assert_eq!(
        found,
        [
            ("b.md".to_owned(), "a.md#沒有".to_owned()),
            ("long.md".to_owned(), "gone.md".to_owned()),
        ]
    );
    assert!(shows(&harness.browser, "斷鏈（2）"));
    assert!(!shows(&harness.browser, "→ gone.md"));
    send(&mut harness, LinkMessage::ToggleBroken(id.clone()));
    assert!(shows(&harness.browser, "→ gone.md"));
    assert!(shows(&harness.browser, "找不到標題"));
    send(
        &mut harness,
        LinkMessage::Broken {
            library: id,
            index: 1,
            background: false,
        },
    );
    assert_eq!(harness.active_path(), source);
    let final_block = harness.loaded().document.blocks().len() - 1;
    let position = harness.active().history.current().position.expect("有位置");
    assert_eq!(position.block, final_block);
}
