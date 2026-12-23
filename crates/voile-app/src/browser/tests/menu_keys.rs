use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::widget::operation;
use iced::{Event, Point, mouse};
use iced_test::core::input_method;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, long_document};
use super::search::{settings, with_libraries};
use crate::browser::menu::MenuMessage;
use crate::browser::organize::OrganizeMessage;
use crate::browser::settings::Section;
use crate::browser::tab_menu::TabMenuMessage;
use crate::browser::{Browser, Message};
use crate::editor;

const KEYS: [Named; 6] = [
    Named::ArrowDown,
    Named::ArrowUp,
    Named::Home,
    Named::End,
    Named::Enter,
    Named::Space,
];

pub(super) fn key(named: Named, modifiers: Modifiers) -> Event {
    let text = match named {
        Named::Space => Some(" ".into()),
        Named::Enter => Some("\r".into()),
        _ => None,
    };
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(named),
        modified_key: Key::Named(named),
        physical_key: Physical::Code(Code::F24),
        location: Location::Standard,
        modifiers,
        text,
        repeat: false,
    })
}

pub(super) fn press(harness: &mut Harness, named: Named) {
    harness.interact(
        &[key(named, Modifiers::empty())],
        mouse::Cursor::Unavailable,
    );
}

fn highlight_after(harness: &mut Harness, named: Named) -> Option<usize> {
    press(harness, named);
    harness.browser.highlight
}

fn open_tab_menu(harness: &mut Harness) {
    let id = harness.active().id;
    harness.send(Message::TabMenu(TabMenuMessage::Pointed(Point::new(
        60.0, 20.0,
    ))));
    harness.send(Message::TabMenu(TabMenuMessage::Open(id)));
}

fn open_context(harness: &mut Harness) {
    harness.send(Message::Organize(OrganizeMessage::Context {
        at: Point::new(500.0, 200.0),
        y: 40.0,
        by_key: false,
    }));
}

fn is_open(browser: &Browser) -> bool {
    browser.menu || browser.tab_menu.is_open() || browser.organizer.context_open()
}

fn document(files: &Files) -> Harness {
    let path = files.write("books/a.md", "# 甲\n\n第一段文字。\n");
    with_libraries(files, &[path], &["books"])
}

fn middle_of(harness: &Harness, label: &str) -> Point {
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
    let bounds = ui.find(label).expect("找得到項目").bounds();
    bounds.center()
}

fn hover(harness: &mut Harness, at: Point) {
    harness.interact(
        &[Event::Mouse(mouse::Event::CursorMoved { position: at })],
        mouse::Cursor::Available(at),
    );
}

#[test]
fn the_more_menu_is_walked_with_the_keyboard() {
    let files = Files::new();
    let mut harness = document(&files);
    press(&mut harness, Named::F10);
    assert_eq!(harness.browser.highlight, Some(0));
    assert_eq!(highlight_after(&mut harness, Named::ArrowDown), Some(2));
    assert_eq!(highlight_after(&mut harness, Named::ArrowUp), Some(0));
    let last = highlight_after(&mut harness, Named::ArrowUp);
    assert_eq!(highlight_after(&mut harness, Named::Home), Some(0));
    assert_eq!(highlight_after(&mut harness, Named::End), last);
    assert_eq!(highlight_after(&mut harness, Named::ArrowDown), Some(0));
    press(&mut harness, Named::End);
    press(&mut harness, Named::Enter);
    assert!(!is_open(&harness.browser));
    let section = harness.browser.settings_state().map(|state| state.section);
    assert_eq!(section, Some(Section::About));
}

#[test]
fn the_tab_menu_starts_without_a_highlight_and_runs_with_space() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.send(Message::NewTab);
    let last = harness.browser.tabs.len();
    open_tab_menu(&mut harness);
    assert_eq!(harness.browser.highlight, None);
    press(&mut harness, Named::Enter);
    assert!(harness.browser.tab_menu.is_open());
    assert_eq!(highlight_after(&mut harness, Named::ArrowDown), Some(0));
    press(&mut harness, Named::Escape);
    open_tab_menu(&mut harness);
    assert_eq!(harness.browser.highlight, None);
    let bottom = highlight_after(&mut harness, Named::ArrowUp);
    assert_eq!(highlight_after(&mut harness, Named::Home), Some(0));
    assert_eq!(highlight_after(&mut harness, Named::ArrowUp), bottom);
    assert_eq!(highlight_after(&mut harness, Named::End), bottom);
    assert_eq!(highlight_after(&mut harness, Named::ArrowDown), Some(0));
    press(&mut harness, Named::Space);
    assert!(!is_open(&harness.browser));
    assert_eq!(harness.browser.tabs.len(), last - 1);
}

#[test]
fn the_page_menu_is_walked_with_the_keyboard() {
    let files = Files::new();
    let mut harness = document(&files);
    for (run, start) in [(Named::Enter, Named::ArrowDown), (Named::Space, Named::End)] {
        open_context(&mut harness);
        assert_eq!(harness.browser.highlight, None);
        let expected = if start == Named::End { 4 } else { 0 };
        assert_eq!(highlight_after(&mut harness, start), Some(expected));
        assert_eq!(highlight_after(&mut harness, Named::Home), Some(0));
        assert_eq!(highlight_after(&mut harness, Named::ArrowUp), Some(4));
        assert_eq!(highlight_after(&mut harness, Named::ArrowUp), Some(3));
        assert_eq!(highlight_after(&mut harness, Named::ArrowUp), Some(1));
        press(&mut harness, run);
        assert!(!is_open(&harness.browser));
        assert!(harness.browser.dialog.is_some());
        press(&mut harness, Named::Escape);
        assert!(harness.browser.dialog.is_none());
    }
}

#[test]
fn keys_in_one_batch_each_move_the_highlight() {
    let files = Files::new();
    let mut harness = document(&files);
    press(&mut harness, Named::F10);
    let down = key(Named::ArrowDown, Modifiers::empty());
    harness.interact(&[down.clone(), down], mouse::Cursor::Unavailable);
    assert_eq!(harness.browser.highlight, Some(3));
}

#[test]
fn the_highlight_follows_the_mouse_and_then_the_keyboard() {
    let files = Files::new();
    let mut harness = document(&files);
    press(&mut harness, Named::F10);
    let reload = middle_of(&harness, "重新載入");
    let save = middle_of(&harness, "存檔");
    hover(&mut harness, reload);
    assert_eq!(harness.browser.highlight, Some(2));
    hover(&mut harness, save);
    assert_eq!(harness.browser.highlight, Some(2));
    press(&mut harness, Named::ArrowDown);
    assert_eq!(harness.browser.highlight, Some(3));
    hover(&mut harness, reload + iced::Vector::new(1.0, 0.0));
    assert_eq!(harness.browser.highlight, Some(2));
    hover(&mut harness, Point::new(300.0, 500.0));
    assert_eq!(harness.browser.highlight, Some(2));
}

fn hammer(harness: &mut Harness) {
    for modifiers in [Modifiers::empty(), Modifiers::SHIFT, Modifiers::CTRL] {
        for named in KEYS {
            let runs = matches!(named, Named::Enter | Named::Space) && modifiers.is_empty();
            if !runs {
                harness.interact(&[key(named, modifiers)], mouse::Cursor::Unavailable);
            }
        }
    }
    harness.browser.highlight = None;
    press(harness, Named::Enter);
    press(harness, Named::Space);
}

fn open_each(harness: &mut Harness, index: usize) {
    match index {
        0 => harness.send(Message::Menu(MenuMessage::Open)),
        1 => open_tab_menu(harness),
        _ => open_context(harness),
    }
    assert!(is_open(&harness.browser));
}

#[test]
fn menu_keys_never_reach_the_block_being_edited() {
    let files = Files::new();
    let source = "第一段文字，\n第二行。\n\n- 清單\n- 項目\n";
    let path = files.write("a.md", source);
    let mut harness = Harness::new(&[path]);
    for block in [0, 1] {
        harness.type_at_start(block, "");
        harness.drive(operation::focus(iced::widget::Id::new(editor::EDITOR_ID)));
        let caret = harness.input_method_cursor().expect("編輯框有焦點");
        for index in 0..3 {
            open_each(&mut harness, index);
            hammer(&mut harness);
            assert!(is_open(&harness.browser));
            press(&mut harness, Named::Escape);
            assert!(!is_open(&harness.browser));
            assert!(harness.loaded().editor.is_editing());
            assert_eq!(harness.loaded().document.source(), source);
            assert_eq!(harness.input_method_cursor(), Some(caret));
        }
        press(&mut harness, Named::ArrowDown);
        assert_ne!(harness.input_method_cursor(), Some(caret));
        harness.send(Message::Editor(editor::Message::Close));
    }
}

#[test]
fn menu_keys_never_reach_the_address_bar() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.drive(operation::focus(Browser::address_id()));
    harness.send(Message::AddressChanged("找不到的詞".to_owned()));
    let caret = harness.input_method_cursor().expect("網址列有焦點");
    for index in 0..3 {
        open_each(&mut harness, index);
        hammer(&mut harness);
        press(&mut harness, Named::Escape);
        assert!(!is_open(&harness.browser));
        assert_eq!(harness.browser.address, "找不到的詞");
        assert!(harness.browser.dialog.is_none());
        assert_eq!(harness.input_method_cursor(), Some(caret));
    }
}

#[test]
fn menu_keys_leave_the_page_and_the_selection_alone() {
    let files = Files::new();
    let path = files.write("a.md", &long_document("長", &["一", "二"]));
    let mut harness = Harness::new(&[path]);
    harness.scroll_to(10);
    harness.send(Message::SelectAllKey);
    let selection = harness.loaded().page.selection();
    assert!(selection.is_some());
    let top = harness.layout().scroll_y;
    for index in 0..3 {
        open_each(&mut harness, index);
        hammer(&mut harness);
        press(&mut harness, Named::Escape);
        assert!((harness.layout().scroll_y - top).abs() < 0.5);
        assert_eq!(harness.loaded().page.selection(), selection);
    }
}

#[test]
fn other_shortcuts_close_the_menu_and_still_work() {
    let files = Files::new();
    let mut harness = document(&files);
    press(&mut harness, Named::F10);
    press(&mut harness, Named::F1);
    assert!(!is_open(&harness.browser));
    assert!(harness.browser.dialog.is_some());
}

#[test]
fn keys_of_a_running_composition_are_left_to_the_input_method() {
    let files = Files::new();
    let mut harness = document(&files);
    harness.type_at_start(1, "");
    harness.drive(operation::focus(iced::widget::Id::new(editor::EDITOR_ID)));
    let ime = |event| Event::InputMethod(event);
    let preedit = |text: &str| ime(input_method::Event::Preedit(text.to_owned(), None));
    harness.interact(
        &[ime(input_method::Event::Opened), preedit("ㄓㄨ")],
        mouse::Cursor::Unavailable,
    );
    open_tab_menu(&mut harness);
    for named in KEYS {
        press(&mut harness, named);
        assert!(harness.browser.tab_menu.is_open());
        assert_eq!(harness.browser.highlight, None);
    }
    harness.interact(
        &[
            preedit(""),
            ime(input_method::Event::Commit("注".to_owned())),
        ],
        mouse::Cursor::Unavailable,
    );
    press(&mut harness, Named::ArrowDown);
    assert_eq!(harness.browser.highlight, Some(0));
    assert_eq!(harness.browser.tabs.len(), 1);
}
