use std::thread;
use std::time::{Duration, Instant};

use iced::{Event, Point, mouse, window};

use super::harness::{Files, Harness};
use super::icons::icons;
use super::split::{block_bounds, split_open};
use crate::browser::Message;
use crate::browser::copying::CopiedTimer;
use crate::render::{PieceKey, Selection, Spot};
use crate::theme::Icon;

const SOURCE: &str = "前段文字\r\n\r\n```rust\r\nlet a = \">!密!<\";\r\n\r\n\tlet b = 2;\r\n```\r\n\r\n- 清單\r\n\r\n  ```\r\n  清單裡\r\n  ```\r\n\r\n> ```\r\n> 引言裡\r\n> ```\r\n\r\n    縮排式\r\n    第二行\r\n";
const EXPECTED: [&str; 4] = [
    "let a = \">!密!<\";\n\n\tlet b = 2;",
    "清單裡",
    "引言裡",
    "縮排式\n第二行",
];

fn opened(source: &str) -> (Files, Harness) {
    let files = Files::new();
    let path = files.write("a.md", source);
    let harness = Harness::new(std::slice::from_ref(&path));
    (files, harness)
}

fn button_at(harness: &Harness, nth: usize) -> Point {
    icons(&harness.browser, Icon::Copy)[nth].center()
}

fn mouse_at(harness: &mut Harness, at: Point, event: mouse::Event) {
    harness.interact(&[Event::Mouse(event)], mouse::Cursor::Available(at));
}

fn press(harness: &mut Harness, at: Point) {
    mouse_at(
        harness,
        at,
        mouse::Event::ButtonPressed(mouse::Button::Left),
    );
    mouse_at(
        harness,
        at,
        mouse::Event::ButtonReleased(mouse::Button::Left),
    );
}

fn settle(harness: &mut Harness, at: Point) {
    thread::sleep(Duration::from_millis(230));
    let redraw = Event::Window(window::Event::RedrawRequested(Instant::now()));
    harness.interact(&[redraw], mouse::Cursor::Available(at));
}

fn editing(harness: &Harness) -> bool {
    harness.loaded().editor.cursor().is_some()
}

fn checks(harness: &Harness) -> usize {
    icons(&harness.browser, Icon::Check).len()
}

fn copied_block(harness: &Harness) -> Option<usize> {
    harness.loaded().page.copied().map(|key| key.block)
}

fn first_paragraph() -> Selection {
    let key = PieceKey { block: 0, piece: 0 };
    Selection {
        anchor: Spot { key, offset: 0 },
        focus: Spot {
            key,
            offset: "前段".len(),
        },
    }
}

#[test]
fn every_fenced_and_indented_block_copies_what_a_triple_click_copies() {
    let (_files, mut harness) = opened(SOURCE);
    assert_eq!(icons(&harness.browser, Icon::Copy).len(), EXPECTED.len());
    for (nth, expected) in EXPECTED.iter().enumerate() {
        harness.clipboard.0 = None;
        let button = icons(&harness.browser, Icon::Copy);
        let at = if checks(&harness) == 0 {
            button[nth].center()
        } else {
            button[nth - 1].center()
        };
        press(&mut harness, at);
        assert_eq!(harness.clipboard.0.as_deref(), Some(*expected), "{nth}");
        let serial = harness.browser.copied_timer.serial;
        harness.send(Message::CopyExpired(serial));

        let inside = Point::new(at.x - 100.0, at.y);
        for _ in 0..3 {
            press(&mut harness, inside);
        }
        harness.clipboard.0 = None;
        harness.send(Message::CopyKey);
        assert_eq!(harness.clipboard.0.as_deref(), Some(*expected), "{nth}");
    }
}

#[test]
fn pressing_the_button_neither_edits_nor_clears_the_selection() {
    let (_files, mut harness) = opened(SOURCE);
    let selection = first_paragraph();
    harness.send(Message::Page(crate::render::Message::Select(Some(
        selection,
    ))));
    let center = button_at(&harness, 0);
    let at = Point::new(center.x - 8.0, center.y);

    press(&mut harness, at);
    settle(&mut harness, at);

    assert!(!editing(&harness));
    assert_eq!(harness.loaded().page.selection(), Some(selection));
    assert_eq!(harness.clipboard.0.as_deref(), Some(EXPECTED[0]));
    assert_eq!(checks(&harness), 1);
}

#[test]
fn a_locked_tab_can_still_copy_code() {
    let (_files, mut harness) = opened(SOURCE);
    harness.send(Message::ToggleLock);
    harness.browser.status = None;
    let at = button_at(&harness, 1);

    press(&mut harness, at);
    settle(&mut harness, at);

    assert_eq!(harness.clipboard.0.as_deref(), Some(EXPECTED[1]));
    assert_eq!(harness.status(), "");
    assert!(!editing(&harness));
}

#[test]
fn only_the_last_pressed_block_shows_the_check_until_it_expires() {
    let (_files, mut harness) = opened("```\n甲\n```\n\n```\n乙\n```\n");
    let first = button_at(&harness, 0);
    let second = button_at(&harness, 1);

    press(&mut harness, first);
    assert_eq!(copied_block(&harness), Some(0));
    let older = harness.browser.copied_timer.serial;
    press(&mut harness, second);
    assert_eq!(copied_block(&harness), Some(1));
    assert_eq!(checks(&harness), 1);
    assert_eq!(harness.clipboard.0.as_deref(), Some("乙"));

    harness.send(Message::CopyExpired(older));
    assert_eq!(copied_block(&harness), Some(1));
    let latest = harness.browser.copied_timer.serial;
    harness.send(Message::CopyExpired(latest));
    assert_eq!(copied_block(&harness), None);
    assert_eq!(checks(&harness), 0);
}

#[test]
fn the_check_goes_away_by_itself_after_two_seconds() {
    assert_eq!(CopiedTimer::default().delay, Some(Duration::from_secs(2)));
    let (_files, mut harness) = opened("```\n甲\n```\n");
    harness.browser.copied_timer.delay = Some(Duration::from_millis(1));
    let at = button_at(&harness, 0);

    press(&mut harness, at);

    assert_eq!(harness.clipboard.0.as_deref(), Some("甲"));
    assert_eq!(copied_block(&harness), None);
}

#[test]
fn an_empty_block_has_no_button() {
    let (_files, harness) = opened("```\n```\n");
    assert_eq!(icons(&harness.browser, Icon::Copy).len(), 0);
}

#[test]
fn dragging_across_the_button_keeps_selecting_and_copies_nothing() {
    let (_files, mut harness) = opened("前段文字\n\n```\n第一行\n第二行\n```\n");
    let id = harness.active().id;
    let paragraph = block_bounds(&mut harness, id, 0);
    let code = block_bounds(&mut harness, id, 1);
    let button = button_at(&harness, 0);
    let below = Point::new(button.x - 100.0, code.y + code.height - 20.0);
    let start = Point::new(paragraph.x + 1.0, paragraph.y + 10.0);

    for (from, to) in [(start, button), (button_left(below), button)] {
        mouse_at(
            &mut harness,
            from,
            mouse::Event::ButtonPressed(mouse::Button::Left),
        );
        for at in [to, below] {
            mouse_at(&mut harness, at, mouse::Event::CursorMoved { position: at });
        }
        mouse_at(&mut harness, to, mouse::Event::CursorMoved { position: to });
        mouse_at(
            &mut harness,
            to,
            mouse::Event::ButtonReleased(mouse::Button::Left),
        );
        settle(&mut harness, to);

        assert!(harness.loaded().page.selection().is_some());
        assert_eq!(harness.clipboard.0, None);
        assert_eq!(copied_block(&harness), None);
        assert!(!editing(&harness));
    }
}

fn button_left(at: Point) -> Point {
    Point::new(at.x - 200.0, at.y)
}

#[test]
fn a_drag_may_pass_over_the_button_and_end_beyond_it() {
    let (_files, mut harness) = opened("```\n第一行\n```\n\n後段文字\n");
    let id = harness.active().id;
    let code = block_bounds(&mut harness, id, 0);
    let after = block_bounds(&mut harness, id, 1);
    let button = button_at(&harness, 0);
    let start = Point::new(code.x + 17.0, button.y);
    let end = Point::new(after.x + after.width - 2.0, after.y + 10.0);

    mouse_at(
        &mut harness,
        start,
        mouse::Event::ButtonPressed(mouse::Button::Left),
    );
    for at in [button, end] {
        mouse_at(&mut harness, at, mouse::Event::CursorMoved { position: at });
    }
    mouse_at(
        &mut harness,
        end,
        mouse::Event::ButtonReleased(mouse::Button::Left),
    );

    assert_eq!(
        harness.browser.selected_text().as_deref(),
        Some("第一行\n後段文字")
    );
    assert_eq!(harness.clipboard.0, None);
}

#[test]
fn each_half_of_a_split_copies_and_marks_only_its_own_block() {
    let files = Files::new();
    let (mut harness, left, right) = split_open(&files, &["a.md", "b.md"]);
    for (id, text) in [(left, "左邊"), (right, "右邊")] {
        let path = harness.browser.tab(id).unwrap().path().to_path_buf();
        std::fs::write(path, format!("```\n{text}\n```\n")).unwrap();
        harness.send(Message::On(id, Box::new(Message::Reload)));
    }
    assert_eq!(icons(&harness.browser, Icon::Copy).len(), 2);

    let at = button_at(&harness, 1);
    press(&mut harness, at);
    assert_eq!(harness.clipboard.0.as_deref(), Some("右邊"));
    assert!(harness.loaded_of(left).page.copied().is_none());
    assert!(harness.loaded_of(right).page.copied().is_some());

    let at = button_at(&harness, 0);
    press(&mut harness, at);
    assert_eq!(harness.clipboard.0.as_deref(), Some("左邊"));
    assert!(harness.loaded_of(left).page.copied().is_some());
    assert!(harness.loaded_of(right).page.copied().is_none());
    assert_eq!(checks(&harness), 1);
}
