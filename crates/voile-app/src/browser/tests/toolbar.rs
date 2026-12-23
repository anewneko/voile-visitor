use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::icons::{click_icon, icons};
use super::search::settings;
use crate::browser::bookmarks::{BookmarkMessage, Pane};
use crate::browser::find::{self, FindMessage};
use crate::browser::menu::MenuMessage;
use crate::browser::mode::Mode;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::{Browser, Message};
use crate::theme::Icon;

const WINDOW: (f32, f32) = (1000.0, 700.0);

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

fn picked(message: Message) -> Message {
    Message::Menu(MenuMessage::Pick(Box::new(message)))
}

fn pressed(message: Message) -> Message {
    Message::Shortcut(Box::new(message))
}

fn document(files: &Files) -> Harness {
    let path = files.write("a.md", "# 甲\n\n第一段文字。\n");
    Harness::new(&[path])
}

#[test]
fn the_toolbar_keeps_only_the_frequent_controls() {
    let files = Files::new();
    let harness = document(&files);
    for icon in [
        Icon::SidebarOpen,
        Icon::Back,
        Icon::Forward,
        Icon::Bookmark,
        Icon::More,
    ] {
        assert_eq!(icons(&harness.browser, icon).len(), 1, "{icon:?}");
    }
    for label in [
        "重新載入",
        "儲存",
        "改名／移動…",
        "開啟檔案…",
        "閱讀紀錄",
        "深色主題",
    ] {
        assert!(!shows(&harness.browser, label), "{label}");
    }
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let address = ui.find(Browser::address_id()).expect("找得到網址列");
    assert!(address.bounds().width > 500.0, "{:?}", address.bounds());
}

#[test]
fn the_menu_lists_actions_with_keys_and_greys_out_what_cannot_run() {
    let files = Files::new();
    let mut harness = document(&files);
    assert_eq!(
        click_icon(&harness.browser, Icon::More),
        [Message::Menu(MenuMessage::Open)]
    );
    harness.send(Message::Menu(MenuMessage::Open));
    for label in [
        "開啟檔案…",
        "Ctrl+O",
        "書庫",
        "書籤",
        "閱讀紀錄",
        "設定",
        "Ctrl+,",
        "關於",
        "F1",
    ] {
        assert!(shows(&harness.browser, label), "{label}");
    }
    assert_eq!(clicked(&harness.browser, "儲存"), []);
    assert_eq!(clicked(&harness.browser, "改名／移動…"), []);
    assert_eq!(
        clicked(&harness.browser, "重新載入"),
        [picked(Message::Reload)]
    );
    assert_eq!(
        clicked(&harness.browser, "閱讀紀錄"),
        [picked(Message::Bookmarks(BookmarkMessage::Open(
            Pane::Visits
        )))]
    );
    harness.send(Message::Menu(MenuMessage::Close));
    harness.type_at_start(1, "改");
    harness.send(Message::Menu(MenuMessage::Open));
    assert_eq!(clicked(&harness.browser, "儲存"), [picked(Message::Save)]);
}

#[test]
fn clicking_outside_the_menu_only_closes_it() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.send(Message::Menu(MenuMessage::Open));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let at = Point::new(300.0, 400.0);
    ui.point_at(at);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [Message::Menu(MenuMessage::Close)]);
    harness.send(Message::Menu(MenuMessage::Close));
    assert!(!harness.browser.menu);
}

#[test]
fn picking_closes_the_menu_and_runs_the_action() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.send(Message::Menu(MenuMessage::Open));
    harness.send(picked(Message::Settings(SettingsMessage::Open(
        Section::Keys,
    ))));
    assert!(!harness.browser.menu);
    assert_eq!(
        harness
            .browser
            .settings_state()
            .map(|settings| settings.section),
        Some(Section::Keys)
    );
}

#[test]
fn escape_and_other_shortcuts_close_the_menu() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.send(Message::Menu(MenuMessage::Open));
    harness.send(pressed(Message::Escape));
    assert!(!harness.browser.menu);
    assert!(harness.browser.sidebar.is_shown());
    harness.send(Message::Menu(MenuMessage::Open));
    harness.send(pressed(Message::Sidebar(SidebarMessage::Toggle)));
    assert!(!harness.browser.menu);
    assert!(!harness.browser.sidebar.is_shown());
}

#[test]
fn a_dialog_blocks_shortcuts_except_escape_and_its_own_keys() {
    let files = Files::new();
    let mut harness = document(&files);
    let toggle = |section| pressed(Message::Settings(SettingsMessage::Toggle(section)));
    harness.send(toggle(Section::Appearance));
    assert!(harness.browser.dialog.is_some());
    for message in [
        Message::NewTab,
        Message::Sidebar(SidebarMessage::Toggle),
        Message::ToggleLock,
        Message::Find(FindMessage::Open),
    ] {
        harness.send(pressed(message));
    }
    assert_eq!(harness.browser.tabs.len(), 1);
    assert!(harness.browser.sidebar.is_shown());
    assert!(!harness.active().is_locked());
    assert!(!harness.active().find.open);
    harness.send(toggle(Section::About));
    assert_eq!(
        harness
            .browser
            .settings_state()
            .map(|settings| settings.section),
        Some(Section::About)
    );
    harness.send(toggle(Section::About));
    assert!(harness.browser.dialog.is_none());
    harness.send(toggle(Section::Appearance));
    harness.send(toggle(Section::Appearance));
    assert!(harness.browser.dialog.is_none());
    harness.send(toggle(Section::Keys));
    harness.send(pressed(Message::Escape));
    assert!(harness.browser.dialog.is_none());
}

#[test]
fn the_dialog_covers_the_window_and_closes_from_the_backdrop() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    assert!(shows(&harness.browser, "外觀"));
    assert!(shows(&harness.browser, "網路圖片"));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let corner = Point::new(5.0, 690.0);
    ui.point_at(corner);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: corner }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [Message::CloseDialog]);
}

#[test]
fn the_mode_switch_floats_on_documents_below_the_find_bar() {
    let files = Files::new();
    let mut harness = document(&files);
    assert_eq!(
        clicked(&harness.browser, "鎖定"),
        [Message::SetMode(Mode::Locked)]
    );
    harness.send(Message::Find(FindMessage::Open));
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let input = ui.find(find::input_id()).expect("找得到搜尋列").bounds();
    let switch = ui.find("原始文字").expect("找得到模式開關").bounds();
    assert!(switch.y > input.y + input.height, "{input:?} {switch:?}");
    drop(ui);
    harness.send(Message::NewTab);
    assert!(!shows(&harness.browser, "原始文字"));
    let missing = files.path("不見了.md");
    harness.send(Message::FilesChosen(vec![missing]));
    assert!(!shows(&harness.browser, "原始文字"));
}
