use std::time::{Duration, Instant};

use iced::{Event, Point, Rectangle, mouse, window};
use iced_test::simulator::Simulator;

use super::harness::{Files, Harness};
use super::search::settings;
use crate::browser::Message;
use crate::browser::sidebar::{SIDEBAR_WIDTH, SidebarMessage};
use crate::render;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn block_bounds(harness: &Harness, block: usize) -> Rectangle {
    let id = harness
        .loaded()
        .page
        .container_id(block)
        .cloned()
        .expect("有區塊");
    Simulator::with_size(settings(), WINDOW, harness.browser.view())
        .find(id)
        .expect("找得到區塊")
        .bounds()
}

fn reached(messages: &[Message]) -> usize {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Page(render::Message::Select(Some(selection))) => {
                Some(selection.focus.key.block)
            }
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn tables_fit_the_narrower_reading_area_beside_the_sidebar() {
    let files = Files::new();
    let cell = "很長的儲存格內容會換行".repeat(6);
    let source = format!("| 甲 | 乙 |\n| --- | --- |\n| {cell} | {cell} |\n");
    let path = files.write("table.md", &source);
    let mut harness = Harness::new(&[path]);
    assert!(harness.browser.sidebar.is_shown());
    let beside = block_bounds(&harness, 0);
    harness.send(Message::Sidebar(SidebarMessage::Toggle));
    let alone = block_bounds(&harness, 0);
    assert!(beside.x >= SIDEBAR_WIDTH, "{beside:?}");
    assert!(beside.x + beside.width <= WINDOW.0, "{beside:?}");
    assert!(beside.width < alone.width, "{beside:?} / {alone:?}");
    assert!(beside.height > alone.height, "{beside:?} / {alone:?}");
}

#[test]
fn dragging_past_the_bottom_edge_scrolls_beside_the_sidebar() {
    let files = Files::new();
    let paragraphs: Vec<String> = (0..80).map(|n| format!("第{n}段\n")).collect();
    let source = paragraphs.join("\n");
    let path = files.write("long.md", &source);
    let harness = Harness::new(&[path]);
    assert!(harness.browser.sidebar.is_shown());
    let first = block_bounds(&harness, 0);
    assert!(first.x >= SIDEBAR_WIDTH, "{first:?}");
    let from = Point::new(first.x + 1.0, first.y + 10.0);
    let below = Point::new(first.x + 40.0, WINDOW.1 + 60.0);
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: below });
    let start = Instant::now();
    let frame = |after: u64| {
        Event::Window(window::Event::RedrawRequested(
            start + Duration::from_millis(after),
        ))
    };
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.point_at(from);
    let _ = ui.simulate([press.clone()]);
    ui.point_at(below);
    let _ = ui.simulate([moved.clone()]);
    let before = reached(&ui.into_messages().collect::<Vec<_>>());
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.point_at(from);
    let _ = ui.simulate([press]);
    ui.point_at(below);
    let _ = ui.simulate([moved, frame(0), frame(500), frame(1000)]);
    let after = reached(&ui.into_messages().collect::<Vec<_>>());
    assert!(before > 0, "{before}");
    assert!(after > before + 10, "{before} → {after}");
}
