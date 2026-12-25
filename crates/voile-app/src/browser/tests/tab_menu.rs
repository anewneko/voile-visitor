use iced::{Event, Point, Vector, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, long_document};
use super::search::{settings, with_libraries};
use crate::browser::menu::MenuMessage;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::tab::{Tab, TabId};
use crate::browser::tab_menu::{TabAction, TabMenuMessage};
use crate::browser::{Browser, Message};
use crate::i18n::mode::Notice;
use crate::render;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn menu(message: TabMenuMessage) -> Message {
    Message::TabMenu(message)
}

fn ids(harness: &Harness) -> Vec<TabId> {
    harness.browser.tabs.iter().map(|tab| tab.id).collect()
}

fn pick(harness: &mut Harness, id: TabId, action: TabAction) {
    harness.send(menu(TabMenuMessage::Pick(id, action)));
}

fn open(harness: &mut Harness, id: TabId) {
    harness.send(menu(TabMenuMessage::Pointed(Point::new(300.0, 20.0))));
    harness.send(menu(TabMenuMessage::Open(id)));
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

fn enabled(browser: &Browser, id: TabId) -> Vec<TabAction> {
    let labels = [
        ("關閉分頁", TabAction::Close),
        ("關閉其他分頁", TabAction::CloseOthers),
        ("關閉已儲存的分頁", TabAction::CloseSaved),
        ("加入書籤", TabAction::ToggleBookmark),
        ("複製成 Markdown 連結", TabAction::CopyLink),
        ("在檔案總管中顯示", TabAction::ShowInExplorer),
        ("在檔案樹中顯示", TabAction::ShowInTree),
    ];
    labels
        .into_iter()
        .filter(|&(label, action)| {
            let messages = clicked(browser, label);
            assert!(messages.len() <= 1, "{label}：{messages:?}");
            messages == [menu(TabMenuMessage::Pick(id, action))]
        })
        .map(|(_, action)| action)
        .collect()
}

#[test]
fn a_right_click_opens_the_menu_at_the_cursor_even_when_the_tabs_are_scrolled() {
    let files = Files::new();
    let paths: Vec<_> = (0..8)
        .map(|index| files.write(&format!("{index}.md"), "內文\n"))
        .collect();
    let harness = Harness::new(&paths);
    let at = Point::new(500.0, 20.0);
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
    let mut picked = Vec::new();
    for scrolled in [0.0, 410.0] {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        ui.point_at(at);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels {
                    x: -scrolled,
                    y: 0.0,
                },
            }),
            press.clone(),
        ]);
        let messages: Vec<Message> = ui
            .into_messages()
            .filter(|message| matches!(message, Message::TabMenu(_)))
            .collect();
        let [
            Message::TabMenu(TabMenuMessage::Pointed(point)),
            Message::TabMenu(TabMenuMessage::Open(id)),
        ] = messages[..]
        else {
            panic!("{messages:?}");
        };
        assert!((point - at) == Vector::ZERO, "{point:?}");
        picked.push(id);
    }
    let all = ids(&harness);
    assert_eq!(picked, [all[2], all[4]]);
}

#[test]
fn documents_and_new_tabs_offer_what_they_can_do() {
    use TabAction::{
        Close, CloseOthers, CloseSaved, CopyLink, ShowInExplorer, ShowInTree, ToggleBookmark,
    };
    let files = Files::new();
    let inside = files.write("books/a.md", "# 甲\n");
    let outside = files.write("外面/b.md", "# 乙\n");
    let mut harness = with_libraries(
        &files,
        &[inside, outside, files.path("沒有.md")],
        &["books"],
    );
    harness.send(Message::NewTab);
    let [inside, outside, missing, blank] = ids(&harness)[..] else {
        panic!("應有四個分頁")
    };
    let closing = [Close, CloseOthers, CloseSaved];
    let cases: [(TabId, &[TabAction]); 4] = [
        (
            inside,
            &[ToggleBookmark, CopyLink, ShowInExplorer, ShowInTree],
        ),
        (outside, &[ToggleBookmark, CopyLink, ShowInExplorer]),
        (missing, &[]),
        (blank, &[]),
    ];
    for (id, more) in cases {
        open(&mut harness, id);
        assert_eq!(enabled(&harness.browser, id), [&closing, more].concat());
        assert_eq!(shows(&harness.browser, "Ctrl+W"), id == blank);
        harness.send(menu(TabMenuMessage::Close));
    }
    open(&mut harness, inside);
    assert_eq!(
        clicked(&harness.browser, "鎖定編輯"),
        [menu(TabMenuMessage::Pick(inside, TabAction::ToggleLock))]
    );
    harness.send(menu(TabMenuMessage::Close));
    open(&mut harness, blank);
    assert_eq!(clicked(&harness.browser, "鎖定編輯"), []);
}

#[test]
fn the_menu_closes_from_escape_shortcuts_and_outside_but_never_opens_while_dragging() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[path]);
    let id = ids(&harness)[0];
    harness.send(Message::TabPressed(id));
    open(&mut harness, id);
    assert!(!harness.browser.tab_menu.is_open());
    harness.send(Message::DragEnded);
    let shortcut = |message| Message::Shortcut(Box::new(message));
    for closing in [
        shortcut(Message::Escape),
        shortcut(Message::ToggleLock),
        menu(TabMenuMessage::Close),
    ] {
        harness.send(Message::Menu(MenuMessage::Open));
        open(&mut harness, id);
        assert!(!harness.browser.menu);
        assert!(shows(&harness.browser, "關閉其他分頁"));
        harness.send(closing);
        assert!(!harness.browser.tab_menu.is_open());
    }
    open(&mut harness, id);
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.point_at(Point::new(100.0, 600.0));
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [menu(TabMenuMessage::Close)]);
}

#[test]
fn close_and_lock_work_on_the_picked_tab_only() {
    let files = Files::new();
    let paths = [files.write("a.md", "甲\n"), files.write("b.md", "乙\n")];
    let mut harness = Harness::new(&paths);
    let [a, b] = ids(&harness)[..] else {
        panic!("應有兩個分頁")
    };
    pick(&mut harness, b, TabAction::ToggleLock);
    let locked: Vec<bool> = harness.browser.tabs.iter().map(Tab::is_locked).collect();
    assert_eq!(locked, [false, true]);
    assert_eq!(harness.browser.active, Some(a));
    assert_eq!(harness.status(), "已鎖定分頁「b.md」的編輯");
    open(&mut harness, b);
    assert!(shows(&harness.browser, "解除鎖定"));
    pick(&mut harness, b, TabAction::ToggleLock);
    assert!(!harness.browser.tabs[1].is_locked());
    pick(&mut harness, a, TabAction::ToggleLock);
    assert_eq!(harness.status(), Notice::Locked.to_string());
    pick(&mut harness, b, TabAction::Close);
    assert_eq!(ids(&harness), [a]);
}

#[test]
fn bookmarking_a_background_tab_remembers_where_it_was_left() {
    let files = Files::new();
    let paths = [
        files.write("a.md", &long_document("長文", &["第一節", "第二節"])),
        files.write("b.md", "乙\n"),
    ];
    let mut harness = Harness::new(&paths);
    let [a, b] = ids(&harness)[..] else {
        panic!("應有兩個分頁")
    };
    let block = harness.heading_block("第一節");
    harness.scroll_to(block + 2);
    harness.send(Message::TabPressed(b));
    harness.send(Message::DragEnded);
    pick(&mut harness, a, TabAction::ToggleBookmark);
    assert_eq!(harness.browser.active, Some(b));
    let saved = harness.browser.bookmarks.list.get(&paths[0]).unwrap();
    assert_eq!(saved.section.as_deref(), Some("第一節"));
    assert!(harness.browser.bookmarks.list.get(&paths[1]).is_none());
    pick(&mut harness, a, TabAction::ToggleBookmark);
    assert!(harness.browser.bookmarks.list.get(&paths[0]).is_none());
}

#[test]
fn a_copied_link_opens_the_document_from_another_one() {
    let files = Files::new();
    let paths = [
        files.write("books/筆記/我的 筆記.md", "# 我的筆記\n"),
        files.write("外面/x y.md", "沒有標題\n"),
        files.write("books/別處/b.md", "乙\n"),
    ];
    let mut harness = with_libraries(&files, &paths, &["books"]);
    let all = ids(&harness);
    harness.send(Message::TabPressed(all[2]));
    harness.send(Message::DragEnded);
    for (index, start) in [(0, "[我的筆記](</筆記/我的 筆記.md>)"), (1, "[x y](<")] {
        pick(&mut harness, all[index], TabAction::CopyLink);
        let link = harness
            .status()
            .trim_start_matches("已複製連結：")
            .to_owned();
        assert!(link.starts_with(start), "{link}");
        let dest = voile_core::graph::links(&voile_core::document::Document::new(link))[0]
            .dest
            .clone();
        harness.send(Message::Page(render::Message::LinkClicked(dest)));
        assert_eq!(harness.active_path(), paths[index]);
        harness.send(Message::Back);
    }
}

#[test]
fn showing_a_background_tab_in_the_tree_switches_expands_and_scrolls_to_it() {
    let files = Files::new();
    for index in 0..60 {
        files.write(&format!("books/a{index:02}/x.md"), "內文\n");
    }
    let target = files.write("books/zz/深/目標.md", "# 目標\n");
    let paths = [files.path("books/a00/x.md"), target];
    let mut harness = with_libraries(&files, &paths, &["books"]);
    let task = harness.browser.refresh_tree();
    harness.drive(task);
    harness.send(Message::Sidebar(SidebarMessage::Shelf(files.path("books"))));
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    let all = ids(&harness);
    pick(&mut harness, all[1], TabAction::ShowInTree);
    assert_eq!(harness.browser.active, Some(all[1]));
    assert!(harness.browser.sidebar.is_shown());
    assert!(harness.browser.sidebar.is_shelf_open(&files.path("books")));
    assert!(
        harness
            .browser
            .sidebar
            .is_folder_open(&files.path("books/zz/深"))
    );
    let row = harness.current_tree_row();
    assert!(row.scrolled > 0.0 && row.is_visible(), "{row:?}");
}

#[test]
fn a_document_the_tree_does_not_list_is_explained() {
    let files = Files::new();
    let path = files.write("books/a.txt", "純文字\n");
    let mut harness = with_libraries(&files, &[path], &["books"]);
    let id = ids(&harness)[0];
    pick(&mut harness, id, TabAction::ShowInTree);
    assert!(harness.status().starts_with("檔案樹裡還沒有這份文件"));
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app tab_menu_snapshots -- --ignored --nocapture"]
fn tab_menu_snapshots() {
    let dir = std::env::temp_dir()
        .join("voile-wpv-snapshots")
        .join("menu");
    let _ = std::fs::remove_dir_all(&dir);
    let files = Files::new();
    let paths = [
        files.write("books/a.md", "# 甲\n\n內文\n"),
        files.write("外面/b.md", "# 乙\n"),
    ];
    let mut harness = with_libraries(&files, &paths, &["books"]);
    harness.type_at_start(1, "改");
    harness.send(Message::NewTab);
    let all = ids(&harness);
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        for (name, id) in [("document", all[0]), ("outside", all[1]), ("blank", all[2])] {
            open(&mut harness, id);
            shoot(&harness, &dir.join(format!("{name}-{dark}.png")));
        }
        pick(&mut harness, all[1], TabAction::CloseOthers);
        shoot(&harness, &dir.join(format!("confirm-{dark}.png")));
        harness.send(Message::CloseDialog);
    }
    eprintln!("截圖：{}", dir.display());
}

fn shoot(harness: &Harness, file: &std::path::Path) {
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let snapshot = ui.snapshot(&harness.browser.theme()).expect("可截圖");
    assert!(snapshot.matches_image(file).expect("可寫入"));
}
