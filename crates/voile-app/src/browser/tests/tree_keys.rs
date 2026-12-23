use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use iced::widget::operation;
use iced::{Event, Point, mouse, window};
use iced_test::core::time;
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::menu_keys::{key, press};
use super::search::settings;
use super::tree_menu::right_click;
use super::tree_rename::library;
use crate::browser::dialog::Dialog;
use crate::browser::find::{self, FindMessage};
use crate::browser::mode::Mode;
use crate::browser::sidebar::SidebarMessage;
use crate::browser::sidebar::chosen::TreeItem;
use crate::browser::tagging;
use crate::browser::{Browser, Message};
use crate::editor;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn click(harness: &mut Harness, label: &str, button: mouse::Button) {
    let at = {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        ui.find(label).expect("找得到這一列").bounds().center()
    };
    click_at(harness, at, button);
}

fn click_at(harness: &mut Harness, at: Point, button: mouse::Button) {
    let cursor = mouse::Cursor::Available(at);
    for event in [
        mouse::Event::ButtonPressed(button),
        mouse::Event::ButtonReleased(button),
    ] {
        harness.interact(&[Event::Mouse(event)], cursor);
    }
}

fn redraw(harness: &mut Harness) {
    let event = Event::Window(window::Event::RedrawRequested(time::Instant::now()));
    harness.interact(&[event], mouse::Cursor::Unavailable);
}

fn chosen(harness: &Harness) -> Option<String> {
    harness.browser.sidebar.chosen().map(TreeItem::name)
}

fn deleting(harness: &Harness) -> Option<String> {
    match &harness.browser.dialog {
        Some(Dialog::Delete(form)) => Some(form.item.name()),
        Some(other) => panic!("不該是這個彈窗：{other:?}"),
        None => None,
    }
}

fn renaming(harness: &Harness) -> Option<String> {
    match &harness.browser.dialog {
        Some(Dialog::Rename(form)) => Some(form.item.name()),
        _ => None,
    }
}

fn expect_keys(harness: &mut Harness, name: &str) {
    redraw(harness);
    assert_eq!(chosen(harness).as_deref(), Some(name));
    press(harness, Named::Delete);
    assert_eq!(deleting(harness).as_deref(), Some(name));
    press(harness, Named::Delete);
    press(harness, Named::F2);
    assert_eq!(deleting(harness).as_deref(), Some(name));
    harness.send(Message::Escape);
    press(harness, Named::F2);
    assert_eq!(renaming(harness).as_deref(), Some(name));
    harness.send(Message::Escape);
}

fn expect_nothing(harness: &mut Harness) {
    redraw(harness);
    press(harness, Named::Delete);
    assert_eq!(harness.browser.dialog, None);
}

fn outside_library() -> (Files, Harness) {
    let (files, mut harness) = library(&[]);
    let outside = files.write("outside.md", "# 外\n\n一段文字\n");
    harness.send(Message::FilesChosen(vec![outside]));
    (files, harness)
}

#[test]
fn a_pressed_row_takes_the_keys_however_it_was_pressed() {
    let (_files, mut harness) = outside_library();
    click(&mut harness, "a.md", mouse::Button::Left);
    assert!(harness.active_path().ends_with("a.md"));
    expect_keys(&mut harness, "a.md");
    click(&mut harness, "b.md", mouse::Button::Middle);
    assert!(harness.active_path().ends_with("a.md"));
    expect_keys(&mut harness, "b.md");
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    click(&mut harness, "lone.md", mouse::Button::Left);
    harness.send(Message::ModifiersChanged(Modifiers::empty()));
    assert!(harness.active_path().ends_with("a.md"));
    expect_keys(&mut harness, "lone.md");
    click(&mut harness, "notes", mouse::Button::Left);
    expect_keys(&mut harness, "notes");
    right_click(&mut harness, "notes");
    assert!(harness.browser.sidebar.menu.is_open());
    press(&mut harness, Named::Delete);
    assert_eq!(deleting(&harness).as_deref(), Some("notes"));
    assert!(!harness.browser.sidebar.menu.is_open());
}

#[test]
fn a_library_name_and_a_held_key_have_no_target() {
    let (_files, mut harness) = outside_library();
    click(&mut harness, "notes", mouse::Button::Left);
    let mut held = key(Named::Delete, Modifiers::empty());
    if let Event::Keyboard(iced::keyboard::Event::KeyPressed { repeat, .. }) = &mut held {
        *repeat = true;
    }
    harness.interact(&[held], mouse::Cursor::Unavailable);
    assert_eq!(harness.browser.dialog, None);
    click(&mut harness, "books", mouse::Button::Left);
    expect_nothing(&mut harness);
    right_click(&mut harness, "books");
    expect_nothing(&mut harness);
    press(&mut harness, Named::F2);
    assert!(
        harness
            .status()
            .starts_with("只有書庫內的文件可以改名或移動")
    );
}

#[test]
fn leaving_the_tree_ends_it() {
    type Leave = fn(&mut Harness);
    let ways: [(&str, Leave); 5] = [
        ("點頁面", |harness| {
            click_at(harness, Point::new(700.0, 600.0), mouse::Button::Left);
        }),
        ("換分頁", |harness| {
            harness.send(Message::CycleTab { forward: true });
        }),
        ("隱藏檔案樹", |harness| {
            harness.send(Message::Sidebar(SidebarMessage::Toggle));
        }),
        ("網址列取得焦點", |harness| {
            redraw(harness);
            harness.send(Message::FocusAddress);
        }),
        ("頁內搜尋", |harness| {
            redraw(harness);
            harness.send(Message::Find(FindMessage::Open));
        }),
    ];
    for (way, leave) in ways {
        let (_files, mut harness) = outside_library();
        click(&mut harness, "a.md", mouse::Button::Middle);
        assert_eq!(chosen(&harness).as_deref(), Some("a.md"));
        leave(&mut harness);
        redraw(&mut harness);
        assert_eq!(chosen(&harness), None, "{way}");
        expect_nothing(&mut harness);
    }
}

#[test]
fn a_focused_input_or_editor_keeps_the_delete_key() {
    type Focus = fn(&mut Harness);
    let focuses: [(&str, Focus); 6] = [
        ("網址列", |harness| harness.send(Message::FocusAddress)),
        ("搜尋列", |harness| {
            harness.send(Message::Find(FindMessage::Open));
            harness.drive(operation::focus(find::input_id()));
        }),
        ("標籤輸入框", |harness| {
            harness.send(Message::Tagging(tagging::TagMessage::Open));
            harness.drive(operation::focus(tagging::input_id()));
        }),
        ("段落的編輯框", |harness| {
            harness.type_at_start(1, "字");
        }),
        ("程式碼的編輯框", |harness| {
            harness.type_at_start(2, "字");
        }),
        ("原始文字", |harness| {
            harness.send(Message::SetMode(Mode::Source));
            harness.drive(operation::focus(editor::EDITOR_ID));
        }),
    ];
    for (name, focus) in focuses {
        let (files, mut harness) = library(&[]);
        let path = files.write("books/e.md", "# 題\n\n段落\n\n```\ncode\n```\n");
        harness.send(Message::FilesChosen(vec![path.clone()]));
        focus(&mut harness);
        harness.rebuild();
        assert!(focused(&mut harness), "{name} 應該有焦點");
        harness.browser.sidebar.pretend_chosen(&path);
        press(&mut harness, Named::Delete);
        assert_eq!(harness.browser.dialog, None, "{name}");
    }
}

fn focused(harness: &mut Harness) -> bool {
    let (sender, receiver) = std::sync::mpsc::channel();
    let probe = crate::browser::update::when_focused(move |found| {
        let _ = sender.send(found);
        iced::Task::none()
    });
    harness.drive(probe);
    receiver.try_recv().unwrap_or(false)
}

#[test]
fn f2_moves_the_current_document_when_the_tree_is_not_active() {
    let (_files, mut harness) = outside_library();
    assert!(!Browser::can_move(&harness.browser));
    press(&mut harness, Named::F2);
    assert_eq!(harness.browser.dialog, None);
    assert!(
        harness
            .status()
            .starts_with("只有書庫內的文件可以改名或移動")
    );
}
