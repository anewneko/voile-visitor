use std::time::{Duration, Instant};
use std::{fs, thread};

use iced::keyboard::{Key, Modifiers};
use iced::{Event, Point, Settings, mouse, window};
use iced_test::simulator::{self, Simulator};

use super::harness::{Files, Harness, double_click_elapsed};
use super::split::block_bounds;
use crate::browser::Message;
use crate::browser::input::shortcut;
use crate::editor;
use crate::i18n::mode::Notice;
use crate::render::{self, DEFAULT_FONT, PieceKey, Selection, Spot};

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn toggle(block: usize, at: usize) -> Message {
    Message::Page(render::Message::ToggleTask { block, at })
}

fn editing(harness: &Harness) -> bool {
    harness.loaded().editor.cursor().is_some()
}

fn spot(block: usize, offset: usize) -> Spot {
    Spot {
        key: PieceKey { block, piece: 0 },
        offset,
    }
}

#[test]
fn ctrl_c_asks_to_copy_but_ctrl_shift_c_does_not() {
    let key = Key::Character("c".into());
    assert_eq!(
        shortcut(&key, Some('c'), Modifiers::CTRL),
        Some(Message::CopyKey)
    );
    assert_eq!(
        shortcut(&key, Some('c'), Modifiers::CTRL | Modifiers::SHIFT),
        None
    );
}

#[test]
fn toggling_a_task_is_one_undoable_edit_that_saves_one_character() {
    let files = Files::new();
    let original = "- [ ] 甲\r\n- [X] 乙\r\n";
    let a = files.write("a.md", original);
    let mut harness = Harness::new(std::slice::from_ref(&a));

    harness.send(toggle(0, 3));
    assert_eq!(
        harness.loaded().document.source(),
        "- [x] 甲\r\n- [X] 乙\r\n"
    );
    assert!(harness.active().is_modified());
    assert!(harness.browser.title().starts_with("● a.md"));
    let draft = harness.store().load(&a).unwrap().expect("有草稿");
    assert_eq!(draft.text, "- [x] 甲\r\n- [X] 乙\r\n");

    let second = "- [ ] 甲\r\n- [".len();
    harness.send(toggle(0, second));
    assert_eq!(
        harness.loaded().document.source(),
        "- [x] 甲\r\n- [ ] 乙\r\n"
    );

    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(
        harness.loaded().document.source(),
        "- [x] 甲\r\n- [X] 乙\r\n"
    );
    harness.send(Message::Save);
    let saved = fs::read(&a).unwrap();
    let differing: Vec<usize> = saved
        .iter()
        .zip(original.as_bytes())
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(saved.len(), original.len());
    assert_eq!(differing, [3]);
    assert!(!harness.active().is_modified());
}

#[test]
fn a_locked_tab_does_not_toggle_tasks() {
    let files = Files::new();
    let a = files.write("a.md", "- [ ] 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::ToggleLock);
    harness.send(toggle(0, 3));
    assert_eq!(harness.loaded().document.source(), "- [ ] 甲\n");
    assert!(!harness.active().is_modified());
    assert_eq!(harness.status(), Notice::Locked.to_string());
}

#[test]
fn toggling_while_editing_another_block_leaves_the_editor() {
    let files = Files::new();
    let a = files.write("a.md", "第一段\n\n- [ ] 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.type_at_start(0, "新");
    assert!(editing(&harness));
    harness.send(toggle(1, 3));
    assert!(!editing(&harness));
    assert_eq!(harness.loaded().document.source(), "新第一段\n\n- [x] 甲\n");
    harness.send(Message::Editor(editor::Message::Undo));
    assert_eq!(harness.loaded().document.source(), "新第一段\n\n- [ ] 甲\n");
}

#[test]
fn a_marker_that_no_longer_matches_is_ignored() {
    let files = Files::new();
    let a = files.write("a.md", "- [ ] 甲\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(toggle(0, 0));
    harness.send(toggle(5, 3));
    assert_eq!(harness.loaded().document.source(), "- [ ] 甲\n");
    assert!(!harness.active().is_modified());
}

#[test]
fn selecting_text_leaves_the_editor_and_editing_clears_the_selection() {
    let files = Files::new();
    let a = files.write("a.md", "第一段\n\n第二段\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.type_at_start(0, "新");
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(1, 0),
        focus: spot(1, "第二".len()),
    }))));
    assert!(!editing(&harness));
    assert_eq!(harness.browser.selected_text().as_deref(), Some("第二"));

    harness.type_at_start(1, "再");
    assert_eq!(harness.browser.selected_text(), None);
}

#[test]
fn dragging_in_the_browser_selects_instead_of_editing_and_a_click_still_edits() {
    let files = Files::new();
    let a = files.write("a.md", "第一段文字\n\n第二段文字\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    let id = harness
        .loaded()
        .page
        .container_id(0)
        .cloned()
        .expect("有區塊");
    let settings = Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    };
    let bounds = Simulator::with_size(settings.clone(), WINDOW, harness.browser.view())
        .find(id)
        .expect("找得到區塊")
        .bounds();
    let from = Point::new(bounds.x + 1.0, bounds.y + 10.0);
    let to = Point::new(bounds.x + 600.0, bounds.y + 10.0);

    let mut ui = Simulator::with_size(settings.clone(), WINDOW, harness.browser.view());
    ui.point_at(from);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    ui.point_at(to);
    let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: to })]);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, Message::Editor(_))),
        "{messages:?}"
    );
    for message in messages {
        harness.send(message);
    }
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("第一段文字")
    );
    assert!(!editing(&harness));

    let mut ui = Simulator::with_size(settings, WINDOW, harness.browser.view());
    ui.point_at(from);
    let _ = ui.simulate(simulator::click().chain([double_click_elapsed()]));
    let messages: Vec<Message> = ui.into_messages().collect();
    for message in messages {
        harness.send(message);
    }
    assert!(editing(&harness));
    assert_eq!(harness.browser.selected_text(), None);
}

#[test]
fn a_locked_tab_can_still_select_text() {
    let files = Files::new();
    let a = files.write("a.md", "# 標題\n\n內文\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::ToggleLock);
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(0, 0),
        focus: spot(1, "內文".len()),
    }))));
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("標題\n內文")
    );
    harness.send(Message::CopyKey);
    harness.send(Message::Page(render::Message::Select(None)));
    assert_eq!(harness.browser.selected_text(), None);
}

#[test]
fn a_slow_double_click_in_a_locked_tab_still_selects_a_word() {
    let files = Files::new();
    let a = files.write("a.md", "今天很開心，hello world\n");
    let mut harness = Harness::new(std::slice::from_ref(&a));
    harness.send(Message::ToggleLock);
    let id = harness.active().id;
    let block = block_bounds(&mut harness, id, 0);
    let cursor = mouse::Cursor::Available(Point::new(block.x + 20.0, block.y + 10.0));
    let click = [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ];

    harness.interact(&click, cursor);
    thread::sleep(Duration::from_millis(220));
    let settled = Event::Window(window::Event::RedrawRequested(Instant::now()));
    harness.interact(&[settled], cursor);
    assert_eq!(harness.status(), Notice::Locked.to_string());
    assert_eq!(harness.browser.selected_text(), None);

    harness.interact(&click, cursor);
    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("今天很開心")
    );
    assert!(!editing(&harness));
}
