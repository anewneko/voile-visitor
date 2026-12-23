use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness, long_document};
use super::menu_keys::{key, press};
use super::search::{settings, with_libraries};
use super::split::split;
use crate::browser::Message;
use crate::browser::menu::MenuMessage;
use crate::browser::settings::{Section, SettingsMessage};
use crate::browser::split::SplitMessage;
use crate::browser::watching;
use crate::render::{self, PieceKey, Selection, Spot};

const CONTENT_LEFT: f32 = 240.0;

fn shift_f10(harness: &mut Harness) {
    harness.interact(
        &[key(Named::F10, Modifiers::SHIFT)],
        mouse::Cursor::Unavailable,
    );
}

fn select(harness: &mut Harness, from: (usize, usize), to: (usize, usize)) {
    let spot = |(block, offset)| Spot {
        key: PieceKey { block, piece: 0 },
        offset,
    };
    harness.send(Message::Page(render::Message::Select(Some(Selection {
        anchor: spot(from),
        focus: spot(to),
    }))));
}

fn context(harness: &Harness) -> (Point, Option<usize>) {
    harness.browser.organizer.context.expect("右鍵選單開著")
}

fn block_bounds(harness: &Harness, block: usize) -> iced::Rectangle {
    let page = &harness.loaded().page;
    let id = page.container_id(block).cloned().expect("有區塊");
    let mut ui = Simulator::with_size(settings(), (1000.0, 700.0), harness.browser.view());
    ui.find(id).expect("找得到區塊").bounds()
}

fn three(files: &Files) -> Harness {
    let path = files.write("books/a.md", "# 甲\n\n第一段文字。\n\n第二段文字。\n");
    with_libraries(files, &[path], &["books"])
}

#[test]
fn f10_opens_and_closes_the_more_menu() {
    let files = Files::new();
    let mut harness = three(&files);
    press(&mut harness, Named::F10);
    assert!(harness.browser.menu);
    press(&mut harness, Named::F10);
    assert!(!harness.browser.menu);
    harness.send(Message::Menu(MenuMessage::Open));
    assert_eq!(harness.browser.highlight, None);
    press(&mut harness, Named::F10);
    assert!(!harness.browser.menu);
    shift_f10(&mut harness);
    assert!(harness.browser.organizer.context_open());
    press(&mut harness, Named::F10);
    assert!(harness.browser.menu);
    assert!(!harness.browser.organizer.context_open());
    shift_f10(&mut harness);
    assert!(!harness.browser.menu);
    assert!(harness.browser.organizer.context_open());
}

#[test]
fn a_held_key_does_not_flicker_the_menu() {
    let files = Files::new();
    let mut harness = three(&files);
    press(&mut harness, Named::F10);
    let held = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::F10),
        modified_key: Key::Named(Named::F10),
        physical_key: Physical::Code(Code::F10),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: true,
    });
    harness.interact(&[held], mouse::Cursor::Unavailable);
    assert!(harness.browser.menu);
}

#[test]
fn without_a_selection_the_page_menu_opens_at_the_top_left() {
    let files = Files::new();
    let mut harness = three(&files);
    press(&mut harness, Named::ContextMenu);
    let (at, block) = context(&harness);
    let first = block_bounds(&harness, 0);
    assert!((at.x - CONTENT_LEFT - 8.0).abs() < 2.0, "{at:?}");
    assert!(at.y < first.y, "{at:?} {first:?}");
    assert_eq!(block, Some(0));
    assert_eq!(harness.browser.highlight, Some(0));
    press(&mut harness, Named::ContextMenu);
    assert!(!harness.browser.organizer.context_open());
}

#[test]
fn the_page_menu_opens_below_the_end_of_the_selection() {
    let files = Files::new();
    let mut harness = three(&files);
    let end = "第二段".len();
    select(&mut harness, (1, 3), (2, end));
    for open in [Named::ContextMenu, Named::F10] {
        if open == Named::F10 {
            shift_f10(&mut harness);
        } else {
            press(&mut harness, open);
        }
        let (at, block) = context(&harness);
        let line = block_bounds(&harness, 2);
        assert!(at.y >= line.y + line.height, "{at:?} {line:?}");
        assert!(at.y < line.y + line.height + 12.0, "{at:?} {line:?}");
        assert!(at.x > line.x + 30.0 && at.x < line.x + 70.0, "{at:?}");
        assert_eq!(block, Some(2));
        press(&mut harness, Named::Escape);
        assert!(harness.loaded().page.has_selection());
    }
}

#[test]
fn a_selection_scrolled_away_falls_back_to_the_corner_but_stays_the_target() {
    let files = Files::new();
    let path = files.write("books/a.md", &long_document("長", &["一", "二"]));
    let mut harness = with_libraries(&files, &[path], &["books"]);
    select(&mut harness, (1, 0), (2, 6));
    harness.scroll_to(30);
    press(&mut harness, Named::ContextMenu);
    let (at, block) = context(&harness);
    assert!((at.x - CONTENT_LEFT - 8.0).abs() < 2.0, "{at:?}");
    assert_eq!(block, Some(2));
}

#[test]
fn the_page_menu_opens_below_the_caret_while_editing() {
    let files = Files::new();
    let source = "# 甲\n\n第一段文字。\n\n- 清單\n- 項目\n";
    let path = files.write("a.md", source);
    let mut harness = Harness::new(&[path]);
    for block in [1, 2] {
        harness.type_at_start(block, "字");
        press(&mut harness, Named::End);
        let caret = harness.input_method_cursor().expect("編輯框有焦點");
        press(&mut harness, Named::ContextMenu);
        let (at, _) = context(&harness);
        assert!((at.x - caret.x).abs() < 1.0, "{at:?} {caret:?}");
        assert!((at.y - caret.y - caret.height - 4.0).abs() < 1.0, "{at:?}");
        assert!(harness.loaded().editor.is_editing());
        press(&mut harness, Named::Escape);
        assert!(harness.loaded().editor.is_editing());
        press(&mut harness, Named::Escape);
        assert!(!harness.loaded().editor.is_editing());
    }
}

#[test]
fn side_by_side_the_page_menu_opens_in_the_focused_half() {
    let files = Files::new();
    let a = files.write("books/a.md", "# 甲\n\n第一段文字。\n");
    let b = files.write("books/b.md", "# 乙\n\n另一段文字。\n");
    let mut harness = with_libraries(&files, &[a, b], &["books"]);
    harness.send(split(SplitMessage::Toggle));
    let mut seen = Vec::new();
    for _ in 0..2 {
        for selected in [false, true] {
            if selected {
                select(&mut harness, (1, 0), (1, 6));
            }
            press(&mut harness, Named::ContextMenu);
            let (at, _) = context(&harness);
            seen.push(at.x);
            press(&mut harness, Named::ArrowDown);
            assert_eq!(harness.browser.highlight, Some(1));
            press(&mut harness, Named::Escape);
            assert!(!harness.browser.organizer.context_open());
        }
        press(&mut harness, Named::F6);
    }
    let middle = f32::midpoint(CONTENT_LEFT, 1000.0);
    assert!(seen[0] > middle && seen[1] > middle, "{seen:?}");
    assert!(seen[2] < middle && seen[3] < middle, "{seen:?}");
}

#[test]
fn dialogs_and_prompts_ignore_the_menu_keys() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n\n第一段文字。\n");
    let mut harness = Harness::new(std::slice::from_ref(&path));
    let try_all = |harness: &mut Harness| {
        press(harness, Named::F10);
        assert!(!harness.browser.menu);
        press(harness, Named::ContextMenu);
        shift_f10(harness);
        assert!(!harness.browser.organizer.context_open());
    };
    harness.send(Message::Settings(SettingsMessage::Open(
        Section::Appearance,
    )));
    try_all(&mut harness);
    assert!(harness.browser.dialog.is_some());
    harness.send(Message::CloseDialog);
    harness.type_at_start(1, "我的");
    files.write("a.md", "# 甲\n\n別人改的。\n");
    harness.send(Message::Watch(watching::Event::Changed(vec![path])));
    assert!(harness.prompt().is_some());
    try_all(&mut harness);
    assert!(harness.prompt().is_some());
}

#[test]
fn pages_without_a_document_have_no_page_menu() {
    let mut harness = Harness::new(&[]);
    press(&mut harness, Named::ContextMenu);
    assert!(!harness.browser.organizer.context_open());
    press(&mut harness, Named::F10);
    assert!(harness.browser.menu);
    assert_eq!(harness.browser.highlight, Some(0));
}
