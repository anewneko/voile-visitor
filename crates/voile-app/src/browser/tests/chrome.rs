use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};
use iced_test::simulator::Simulator;
use voile_core::document::Document;

use super::harness::{Files, Harness};
use super::search::settings;
use crate::browser::chrome::format_label;
use crate::browser::input::shortcut;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::sidebar::SidebarMessage;
use crate::browser::{Browser, Message};

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn shows(browser: &Browser, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, browser.view());
    ui.find(label).is_ok()
}

#[test]
fn the_status_bar_names_format_encoding_and_line_ending() {
    assert_eq!(
        format_label(&Document::new("# 甲\n")),
        "Markdown · UTF-8 · LF"
    );
    assert_eq!(
        format_label(&Document::new("\u{feff}# 甲\r\n乙\r\n")),
        "Markdown · UTF-8 BOM · CRLF"
    );
    let files = Files::new();
    let path = files.write("a.md", "# 甲\r\n");
    let harness = Harness::new(&[path]);
    assert!(shows(&harness.browser, "Markdown · UTF-8 · CRLF"));
    let empty = Harness::new(&[]);
    assert!(!shows(&empty.browser, "Markdown · UTF-8 · LF"));
}

#[test]
fn the_full_path_is_only_in_the_address_bar() {
    let files = Files::new();
    let path = files.write("資料夾/a.md", "# 甲\n");
    let full = path.display().to_string();
    let mut harness = Harness::new(std::slice::from_ref(&path));
    assert_eq!(harness.browser.address, full);
    assert!(shows(&harness.browser, &full));
    harness.browser.address.clear();
    assert!(!shows(&harness.browser, &full));
    harness.send(Message::NewTab);
    assert_eq!(harness.browser.address, "");
}

#[test]
fn f1_opens_about_in_the_settings_and_escape_or_the_close_button_closes_it() {
    let about = Message::Settings(SettingsMessage::Toggle(Section::About));
    assert_eq!(
        shortcut(&Key::Named(Named::F1), None, Modifiers::empty()),
        Some(about.clone())
    );
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let mut harness = Harness::new(&[path]);
    assert!(!shows(&harness.browser, "關於 Voile Visitor"));
    harness.send(about.clone());
    assert!(shows(&harness.browser, "設定"));
    assert!(shows(&harness.browser, "開發中"));
    assert!(shows(&harness.browser, "像逛書庫一樣，瀏覽 Markdown。"));
    harness.send(Message::Escape);
    assert!(harness.browser.dialog.is_none());
    harness.send(about.clone());
    harness.send(about.clone());
    assert!(harness.browser.dialog.is_none());
    harness.send(about);
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let _ = ui.click("×").expect("找得到關閉鈕");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(messages.contains(&Message::CloseDialog), "{messages:?}");
}

#[test]
fn ctrl_b_toggles_the_sidebar() {
    let latin = |c: char| {
        shortcut(
            &Key::Character(c.to_string().into()),
            Some(c),
            Modifiers::CTRL,
        )
    };
    assert_eq!(latin('b'), Some(Message::Sidebar(SidebarMessage::Toggle)));
    assert_eq!(latin('B'), Some(Message::Sidebar(SidebarMessage::Toggle)));
}
