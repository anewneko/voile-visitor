use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::widget::operation;
use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::{settings, with_libraries};
use crate::browser::completion::CompletionMessage;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::tab_menu::TabMenuMessage;
use crate::browser::{Browser, Message};
use crate::editor;

const WINDOW: (f32, f32) = (1000.0, 700.0);
const NOWHERE: mouse::Cursor = mouse::Cursor::Unavailable;

pub(super) fn shelf() -> Files {
    let files = Files::new();
    files.write("books/now.md", "# 目前\n\n## 第一節\n\n### 細項\n");
    files.write("books/docs/inner.md", "# 內頁\n\n## 安裝\n");
    files.write("books/docs/deep/end.md", "# 底\n");
    files.write("books/dog.md", "# 狗\n");
    files.write("books/downloads/x.md", "# 下載\n");
    files.write("books/my notes/讀書 筆記.md", "# 筆記\n\n## 摘要\n");
    files
}

pub(super) fn harness(files: &Files) -> Harness {
    let mut harness = Harness::new(&[files.path("books/now.md")]);
    harness.drive(operation::focus(Browser::address_id()));
    harness
}

pub(super) fn write(harness: &mut Harness, text: &str) {
    harness.send(Message::AddressChanged(text.to_owned()));
}

pub(super) fn key(key: Key, text: Option<&str>, modifiers: Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: Physical::Code(Code::F20),
        location: Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

pub(super) fn press(harness: &mut Harness, named: Named, modifiers: Modifiers) {
    harness.interact(&[key(Key::Named(named), None, modifiers)], NOWHERE);
}

pub(super) fn tab(harness: &mut Harness) -> String {
    press(harness, Named::Tab, Modifiers::empty());
    harness.browser.address.clone()
}

fn back(harness: &mut Harness) -> String {
    press(harness, Named::Tab, Modifiers::SHIFT);
    harness.browser.address.clone()
}

pub(super) fn shows(harness: &Harness, label: &str) -> bool {
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.find(label).is_ok()
}

pub(super) fn center(harness: &Harness, label: &str) -> Point {
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    let found = ui.find(label);
    found
        .unwrap_or_else(|_| panic!("找得到「{label}」"))
        .bounds()
        .center()
}

pub(super) fn click(harness: &mut Harness, at: Point) {
    let button = mouse::Button::Left;
    harness.interact(
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::ButtonPressed(button)),
            Event::Mouse(mouse::Event::ButtonReleased(button)),
        ],
        mouse::Cursor::Available(at),
    );
}

pub(super) fn is_open(harness: &Harness) -> bool {
    harness.browser.completion.is_open()
}

#[test]
fn tab_cycles_through_several_candidates_even_after_a_folder() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    assert_eq!(tab(&mut harness), r"docs\");
    for label in [r"docs\", r"downloads\", "dog.md"] {
        assert!(shows(&harness, label), "{label}");
    }
    assert!(!shows(&harness, r"my notes\"));
    assert_eq!(tab(&mut harness), r"downloads\");
    assert_eq!(tab(&mut harness), "dog.md");
    assert_eq!(tab(&mut harness), r"docs\");
    assert_eq!(back(&mut harness), "dog.md");
    assert_eq!(back(&mut harness), r"downloads\");
}

#[test]
fn shift_tab_starts_from_the_last_candidate() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    assert_eq!(back(&mut harness), "dog.md");
}

#[test]
fn a_lone_folder_is_entered_by_the_next_tab() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "doc");
    assert_eq!(tab(&mut harness), r"docs\");
    assert_eq!(back(&mut harness), r"docs\");
    assert_eq!(tab(&mut harness), r"docs\deep\");
    assert_eq!(tab(&mut harness), r"docs\inner.md");
}

#[test]
fn a_folder_among_several_is_entered_after_the_list_closes() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    tab(&mut harness);
    press(&mut harness, Named::Escape, Modifiers::empty());
    assert!(!is_open(&harness));
    assert_eq!(harness.browser.address, r"docs\");
    assert_eq!(tab(&mut harness), r"docs\deep\");

    write(&mut harness, "do");
    tab(&mut harness);
    let at = center(&harness, r"downloads\");
    click(&mut harness, at);
    assert!(!is_open(&harness));
    assert_eq!(harness.browser.address, r"downloads\");
    assert_eq!(tab(&mut harness), r"downloads\x.md");

    write(&mut harness, "do");
    tab(&mut harness);
    let typed = key(Key::Character("i".into()), Some("i"), Modifiers::empty());
    harness.interact(&[typed], NOWHERE);
    assert_eq!(harness.browser.address, r"docs\i");
    assert!(!is_open(&harness));
    assert_eq!(tab(&mut harness), r"docs\inner.md");
}

#[test]
fn arrows_choose_while_the_list_is_open() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    press(&mut harness, Named::ArrowDown, Modifiers::empty());
    assert_eq!(harness.browser.address, "do");
    tab(&mut harness);
    press(&mut harness, Named::ArrowDown, Modifiers::empty());
    assert_eq!(harness.browser.address, r"downloads\");
    press(&mut harness, Named::ArrowUp, Modifiers::empty());
    press(&mut harness, Named::ArrowUp, Modifiers::empty());
    assert_eq!(harness.browser.address, "dog.md");
}

#[test]
fn separators_and_spaces_follow_what_was_typed() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "../books/my");
    assert_eq!(tab(&mut harness), "../books/my notes/");
    assert_eq!(tab(&mut harness), "../books/my notes/讀書 筆記.md");
    harness.send(Message::AddressSubmitted);
    assert!(!is_open(&harness));
    assert_eq!(
        harness.active_path(),
        files.path("books/my notes/讀書 筆記.md")
    );
    let absolute = format!(r"{}\n", files.path("books").display());
    write(&mut harness, &absolute);
    assert_eq!(tab(&mut harness), format!("{absolute}ow.md"));
}

#[test]
fn an_empty_address_lists_the_folder_of_the_document() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "");
    assert_eq!(tab(&mut harness), r"docs\");
    assert!(shows(&harness, "now.md"));
}

#[test]
fn nothing_found_or_unreadable_keeps_the_text_and_says_so() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "xyz");
    assert_eq!(tab(&mut harness), "xyz");
    assert!(shows(&harness, "沒有符合的資料夾或 Markdown 檔"));
    write(&mut harness, r"沒有\a");
    assert_eq!(tab(&mut harness), r"沒有\a");
    let reason = format!("找不到這個資料夾：{}", files.path("books/沒有").display());
    assert!(shows(&harness, &reason));
}

#[test]
fn sections_of_the_current_and_other_documents_are_completed() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "#");
    assert_eq!(tab(&mut harness), "#目前");
    assert_eq!(tab(&mut harness), "#第一節");
    assert!(shows(&harness, "細項"));
    write(&mut harness, r"docs\inner.md#安");
    assert_eq!(tab(&mut harness), r"docs\inner.md#安裝");
    write(&mut harness, "#沒有");
    assert_eq!(tab(&mut harness), "#沒有");
    assert!(shows(&harness, "沒有符合的章節"));
}

#[test]
fn open_documents_offer_their_unsaved_headings() {
    let files = shelf();
    let mut harness = harness(&files);
    harness.type_at_start(0, "# 新增\n\n");
    harness.send(Message::Editor(editor::Message::Close));
    harness.drive(operation::focus(Browser::address_id()));
    write(&mut harness, "now.md#新");
    assert_eq!(tab(&mut harness), "now.md#新增");
}

#[test]
fn library_documents_offer_the_indexed_headings() {
    let files = shelf();
    let mut harness = with_libraries(&files, &[files.path("books/now.md")], &["books"]);
    files.write("books/dog.md", "# 還沒重新索引\n");
    harness.drive(operation::focus(Browser::address_id()));
    write(&mut harness, "dog.md#");
    assert_eq!(tab(&mut harness), "dog.md#狗");
}

#[test]
fn late_results_never_replace_newer_text() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    let step = || Message::Completion(CompletionMessage::Step { forward: true });
    let late = harness.browser.update(step());
    assert!(is_open(&harness));
    write(&mut harness, "my");
    harness.drive(late);
    assert_eq!(harness.browser.address, "my");
    assert!(!is_open(&harness));

    write(&mut harness, "do");
    let late = harness.browser.update(step());
    write(&mut harness, "my");
    let newer = harness.browser.update(step());
    harness.drive(late);
    assert_eq!(harness.browser.address, "my");
    harness.drive(newer);
    assert_eq!(harness.browser.address, r"my notes\");
}

#[test]
fn tabs_pressed_while_loading_are_counted() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    let step = || Message::Completion(CompletionMessage::Step { forward: true });
    let first = harness.browser.update(step());
    let second = harness.browser.update(step());
    assert_eq!(harness.browser.address, "do");
    harness.drive(second);
    harness.drive(first);
    assert_eq!(harness.browser.address, r"downloads\");
}

#[test]
fn tab_does_nothing_unless_the_address_bar_has_the_focus() {
    let files = shelf();
    let mut harness = Harness::new(&[files.path("books/now.md")]);
    let address = harness.browser.address.clone();
    assert_eq!(tab(&mut harness), address);
    assert!(!is_open(&harness));
}

#[test]
fn clicks_outside_dialogs_and_other_tabs_close_the_list() {
    let files = shelf();
    let mut harness = harness(&files);
    write(&mut harness, "do");
    tab(&mut harness);
    click(&mut harness, Point::new(600.0, 650.0));
    assert!(!is_open(&harness));

    let reopen = |harness: &mut Harness| {
        harness.drive(operation::focus(Browser::address_id()));
        write(harness, "do");
        tab(harness);
        assert!(is_open(harness));
    };
    reopen(&mut harness);
    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    assert!(!is_open(&harness));
    harness.send(Message::CloseDialog);
    reopen(&mut harness);
    harness.send(Message::NewTab);
    assert!(!is_open(&harness));
}

#[test]
fn the_tab_menu_and_the_list_are_never_open_together() {
    let files = shelf();
    let mut harness = harness(&files);
    let id = harness.browser.active.unwrap();
    write(&mut harness, "do");
    tab(&mut harness);
    assert!(is_open(&harness));
    harness.send(Message::TabMenu(TabMenuMessage::Open(id)));
    assert!(harness.browser.tab_menu.is_open());
    assert!(!is_open(&harness));
    tab(&mut harness);
    assert!(is_open(&harness));
    assert!(!harness.browser.tab_menu.is_open());
}

#[test]
fn long_lists_scroll_to_the_current_candidate() {
    let files = Files::new();
    let now = files.write("n00.md", "# 首\n");
    for index in 1..30 {
        files.write(&format!("n{index:02}.md"), "# 頁\n");
    }
    let mut harness = Harness::new(&[now]);
    harness.drive(operation::focus(Browser::address_id()));
    write(&mut harness, "n");
    assert_eq!(back(&mut harness), "n29.md");
    let bottom = harness.browser.completion.offset();
    assert!((bottom - 20.0 * 28.0).abs() < 0.5, "{bottom}");
    assert_eq!(tab(&mut harness), "n00.md");
    assert!(harness.browser.completion.offset().abs() < 0.5);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app completion_snapshots -- --ignored --nocapture"]
fn completion_snapshots() {
    let dir = std::env::temp_dir().join("voile-completion-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    let files = shelf();
    for index in 0..15 {
        files.write(&format!("books/第 {index} 篇.md"), "# 篇\n");
    }
    let mut harness = harness(&files);
    for dark in [false, true] {
        if harness.browser.dark != dark {
            harness.send(Message::ToggleTheme);
        }
        for (name, text) in [("folder", ""), ("section", "#"), ("none", "xyz")] {
            write(&mut harness, text);
            tab(&mut harness);
            let theme = harness.browser.theme();
            let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
            let snapshot = ui.snapshot(&theme).expect("可截圖");
            let suffix = if dark { "dark" } else { "light" };
            let file = dir.join(format!("{name}-{suffix}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    }
    eprintln!("截圖：{}", dir.display());
}
