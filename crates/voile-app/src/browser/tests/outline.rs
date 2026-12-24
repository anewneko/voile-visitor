use std::path::{Path, PathBuf};

use iced::keyboard::Modifiers;
use iced::{Event, Point, Rectangle, mouse};
use iced_test::selector::Candidate;
use iced_test::simulator::Simulator;
use voile_core::library::Registry;
use voile_core::session::OutlineNode;

use super::harness::{Files, Harness, long_document};
use super::search::{index, library_id, settings, with_libraries};
use crate::browser::dialog::Dialog;
use crate::browser::library::{Libraries, LibraryMessage, Status};
use crate::browser::outline::{Listing, OutlineMessage, OutlinePage};
use crate::browser::sidebar::SIDEBAR_WIDTH;
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 900.0);

fn shelf() -> Files {
    let files = Files::new();
    files.write("books/zeta.md", "# 末篇\n\n## 結語\n");
    files.write(
        "books/alpha.md",
        "# 首篇\n\n## 安裝\n\n### 下載\n\n## 設定\n",
    );
    files.write(
        "books/notes/inner.md",
        "---\ntitle: 內頁筆記\n---\n## 摘要\n",
    );
    files.write(
        "books/old.md",
        "---\narchived: true\n---\n# 舊文件\n\n## 下載舊版\n",
    );
    files
}

fn send(harness: &mut Harness, message: OutlineMessage) {
    harness.send(Message::Outline(message));
}

fn open(harness: &mut Harness, folder: &Path) {
    send(harness, OutlineMessage::Open(folder.to_path_buf()));
}

fn page(harness: &Harness) -> &OutlinePage {
    harness.browser.outline.as_ref().expect("有大綱")
}

fn titles(harness: &Harness) -> Vec<String> {
    match &page(harness).listing {
        Listing::Ready(documents) => documents
            .iter()
            .map(voile_core::library::OutlineDocument::display_title)
            .collect(),
        other => panic!("大綱還沒讀好：{other:?}"),
    }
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

fn pick(harness: &mut Harness, path: &Path, anchor: Option<&str>, background: bool) {
    send(
        harness,
        OutlineMessage::Pick {
            path: path.to_path_buf(),
            anchor: anchor.map(str::to_owned),
            background,
        },
    );
}

fn rows(browser: &Browser, pointer: Option<Point>) -> (Vec<(String, Rectangle)>, Vec<Message>) {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    if let Some(at) = pointer {
        ui.point_at(at);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
    }
    let mut found = Vec::new();
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if let Candidate::Text {
            content, bounds, ..
        } = candidate
        {
            found.push((content.to_owned(), bounds));
        }
        None
    });
    (found, ui.into_messages().collect())
}

#[test]
fn hovering_the_tree_adds_nothing_to_the_row() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    let (resting, _) = rows(&harness.browser, None);
    for name in ["books", "notes"] {
        let (_, row) = resting
            .iter()
            .find(|(text, row)| text == name && row.x < SIDEBAR_WIDTH)
            .expect("檔案樹有這一列");
        let (hovered, messages) = rows(&harness.browser, Some(row.center()));
        assert_eq!(hovered, resting, "{name}");
        assert_eq!(messages, [], "{name}");
    }
    assert!(!shows(&harness.browser, "大綱"));
}

#[test]
fn the_outline_lists_documents_in_tree_order_without_archived_ones() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    assert_eq!(harness.browser.dialog, Some(Dialog::Outline));
    assert!(harness.browser.tabs.is_empty());
    assert!(shows(&harness.browser, "大綱：books"));
    assert_eq!(titles(&harness), ["內頁筆記", "首篇", "舊文件", "末篇"]);
    let browser = &harness.browser;
    assert!(shows(browser, "共 3 份文件，另有 1 份已歸檔"));
    assert!(shows(browser, "首篇"));
    assert!(shows(browser, "下載"));
    assert!(shows(browser, "notes"));
    assert!(!shows(browser, "舊文件"));
    send(&mut harness, OutlineMessage::IncludeArchived(true));
    assert!(shows(&harness.browser, "舊文件"));
    assert!(shows(&harness.browser, "共 4 份文件"));
}

#[test]
fn the_filter_keeps_parents_and_ignores_collapsing() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    let alpha = files.path("books/alpha.md");
    send(
        &mut harness,
        OutlineMessage::Toggle(OutlineNode::document(alpha.clone())),
    );
    assert!(!shows(&harness.browser, "安裝"));
    send(&mut harness, OutlineMessage::Filter("下載".to_owned()));
    let browser = &harness.browser;
    assert!(shows(browser, "符合 1 份文件（共 3 份），另有 1 份已歸檔"));
    assert!(shows(browser, "安裝"));
    assert!(shows(browser, "下載"));
    assert!(!shows(browser, "設定"));
    assert!(!shows(browser, "末篇"));
    send(
        &mut harness,
        OutlineMessage::Filter("不存在的詞".to_owned()),
    );
    assert!(shows(
        &harness.browser,
        "沒有符合「不存在的詞」的標題或文件（共 3 份文件），另有 1 份已歸檔"
    ));
}

#[test]
fn documents_and_headings_collapse_and_expand() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    let alpha = files.path("books/alpha.md");
    let install = OutlineNode::heading(alpha.clone(), "安裝".to_owned());
    send(&mut harness, OutlineMessage::Toggle(install.clone()));
    assert!(!shows(&harness.browser, "下載"));
    assert!(shows(&harness.browser, "設定"));
    send(&mut harness, OutlineMessage::CollapseAll);
    assert!(!shows(&harness.browser, "設定"));
    assert!(!shows(&harness.browser, "結語"));
    assert!(shows(&harness.browser, "末篇"));
    assert!(page(&harness).collapsed.contains(&install));
    send(&mut harness, OutlineMessage::ExpandAll);
    assert!(shows(&harness.browser, "下載"));
    assert!(page(&harness).collapsed.is_empty());
    assert_eq!(
        clicked(&harness.browser, "全部收合"),
        [Message::Outline(OutlineMessage::CollapseAll)]
    );
}

#[test]
fn picking_a_heading_opens_the_document_there() {
    let files = Files::new();
    let guide = files.write("books/guide.md", &long_document("指南", &["安裝", "設定"]));
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    assert_eq!(
        clicked(&harness.browser, "設定"),
        [Message::Outline(OutlineMessage::Pick {
            path: guide.clone(),
            anchor: Some("設定".to_owned()),
            background: false,
        })]
    );
    pick(&mut harness, &guide, Some("設定"), false);
    assert_eq!(harness.browser.dialog, None);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.active_path(), guide);
    assert_eq!(harness.top_block().0, harness.heading_block("設定"));
    open(&mut harness, &files.path("books"));
    assert_eq!(harness.browser.dialog, Some(Dialog::Outline));
    pick(&mut harness, &guide, Some("安裝"), false);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.active_path(), guide);
    assert_eq!(harness.top_block().0, harness.heading_block("安裝"));
}

#[test]
fn ctrl_or_middle_click_opens_in_the_background() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    pick(&mut harness, &files.path("books/zeta.md"), None, true);
    assert_eq!(harness.browser.tabs.len(), 1);
    assert_eq!(harness.browser.dialog, Some(Dialog::Outline));
    assert!(harness.status().starts_with("已在背景分頁開啟"));
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    pick(
        &mut harness,
        &files.path("books/alpha.md"),
        Some("設定"),
        false,
    );
    assert_eq!(harness.browser.tabs.len(), 2);
    assert_eq!(harness.browser.dialog, Some(Dialog::Outline));
    harness.send(Message::ModifiersChanged(Modifiers::empty()));
    pick(&mut harness, &files.path("books/gone.md"), None, false);
    assert!(harness.status().starts_with("找不到這份文件"));
}

#[test]
fn another_folder_replaces_the_outline_and_the_same_folder_keeps_it() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    send(&mut harness, OutlineMessage::Filter("下載".to_owned()));
    harness.send(Message::Escape);
    open(&mut harness, &files.path("books"));
    assert_eq!(page(&harness).filter, "下載");
    open(&mut harness, &files.path("books/notes"));
    assert!(harness.browser.tabs.is_empty());
    assert_eq!(titles(&harness), ["內頁筆記"]);
    assert_eq!(page(&harness).filter, "");
    assert!(shows(&harness.browser, "大綱：notes"));
}

#[test]
fn the_outline_follows_library_updates() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[], &["books"]);
    open(&mut harness, &files.path("books"));
    files.write("books/later.md", "# 新來的\n\n## 新章節\n");
    index(&harness);
    let id = library_id(&harness, "books");
    let ready = Status::Ready {
        count: 5,
        archived: 1,
        rebuilt: false,
    };
    harness.send(Message::Library(LibraryMessage::Worker(id, ready)));
    assert_eq!(
        titles(&harness),
        ["內頁筆記", "首篇", "新來的", "舊文件", "末篇"]
    );
    assert!(shows(&harness.browser, "新章節"));
}

fn session_harness(files: &Files, session: &Path) -> Harness {
    let mut harness = Harness::with_stores(&[], &files.path("config/drafts"), Some(session));
    let registry = Registry::load(&files.path("config")).unwrap();
    harness.browser.libraries = Libraries::new(registry);
    harness
}

#[test]
fn the_outline_settings_are_restored_without_opening_the_dialog() {
    let files = shelf();
    let session: PathBuf = files.path("config/session.json");
    let mut first = session_harness(&files, &session);
    first.send(Message::Library(LibraryMessage::Chosen(Some(
        files.path("books"),
    ))));
    index(&first);
    let books = files.path("books");
    open(&mut first, &books);
    let zeta = OutlineNode::document(files.path("books/zeta.md"));
    send(&mut first, OutlineMessage::Toggle(zeta.clone()));
    send(&mut first, OutlineMessage::Filter("下載".to_owned()));
    send(&mut first, OutlineMessage::IncludeArchived(true));
    first.send(Message::CloseRequested);
    drop(first);
    let mut second = session_harness(&files, &session);
    assert_eq!(second.browser.dialog, None);
    let restored = page(&second);
    assert_eq!(restored.folder, books);
    assert_eq!(restored.filter, "下載");
    assert!(restored.include_archived);
    assert!(restored.collapsed.contains(&zeta));
    assert_eq!(restored.listing, Listing::Loading);
    open(&mut second, &books);
    assert_eq!(page(&second).filter, "下載");
    assert!(shows(&second.browser, "下載舊版"));
}
