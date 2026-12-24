use std::fs;
use std::path::Path;

use iced::{Point, Size};

use super::button_snapshots::{Shot, draw};
use super::harness::{Files, Harness};
use super::links::{in_library, index_changed};
use super::repair::{REPAIR, open_from_list, repair, right_click_link};
use super::source_menu::pick;
use crate::browser::Message;
use crate::browser::library::LibraryMessage;
use crate::browser::links::{LinkMessage, RepairMessage};

fn snap(harness: &mut Harness, dir: &Path, name: &str, cursor: Option<Point>) {
    harness.browser.status = None;
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        draw(
            harness.browser.view(),
            &Shot {
                dark,
                scale: 1.0,
                size: Size::new(1000.0, 700.0),
                cursor,
                pressed: false,
                file: dir.join(format!("{name}-{theme}.png")),
            },
        );
    }
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app repair_snapshots -- --ignored --nocapture"]
fn repair_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpar-snapshots");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let files = Files::new();
    let page = files.write(
        "books/概要.md",
        "[安裝指南](指南/安裝指南.md#步驟) 有完整的說明。\n\n\
         [舊的章節](#安裝步驟)\n\n# 概要\n\n## 安裝的步驟\n\n照順序做。\n",
    );
    files.write("books/文件/安裝指南.md", "# 安裝指南\n\n## 步驟\n");
    files.write(
        "books/封存/舊的安裝指南.md",
        "---\ntitle: 舊版安裝說明\narchived: true\n---\n\n內文\n",
    );
    files.write("books/筆記/安裝指南（草稿）.md", "內文\n");
    let long = "很長的資料夾名稱".repeat(8);
    files.write(
        &format!("books/{long}/待辦.md"),
        "# 本週待辦\n\n[安裝](/指南/安裝指南.md) [再看](/指南/安裝指南.md#不存在的節)\n",
    );
    files.write("books/清單.md", "[安裝](指南/安裝指南.md)\n");
    let unsaved = files.write("books/未存.md", "[安裝](指南/安裝指南.md)\n");
    let mut harness = in_library(&files, &[page, unsaved]);
    let tabs: Vec<_> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    harness.send(Message::TabPressed(tabs[1]));
    harness.send(Message::DragEnded);
    harness.type_at_start(0, "未存的字");
    harness.send(Message::Escape);
    harness.send(Message::TabPressed(tabs[0]));
    harness.send(Message::DragEnded);
    index_changed(&mut harness);
    harness.send(Message::Library(LibraryMessage::Open));
    let id = harness.browser.libraries.entries()[0].id().clone();
    harness.send(Message::Links(LinkMessage::ToggleBroken(id)));
    snap(&mut harness, &dir, "list", None);
    harness.send(Message::CloseDialog);
    right_click_link(&mut harness, 0);
    snap(&mut harness, &dir, "menu", None);
    pick(&mut harness, REPAIR);
    snap(&mut harness, &dir, "choose", Some(Point::new(500.0, 270.0)));
    repair(&mut harness, RepairMessage::Pick(0));
    snap(&mut harness, &dir, "confirm", None);
    repair(&mut harness, RepairMessage::Include(1, false));
    let review = harness.browser.dialog.clone();
    repair(&mut harness, RepairMessage::Run);
    snap(&mut harness, &dir, "result", None);
    harness.browser.dialog = review;
    repair(&mut harness, RepairMessage::Back);
    repair(&mut harness, RepairMessage::AskCreate);
    snap(&mut harness, &dir, "create", None);
    harness.send(Message::CloseDialog);
    open_from_list(&mut harness, 0);
    snap(&mut harness, &dir, "heading", None);
    eprintln!("截圖：{}", dir.display());
}
