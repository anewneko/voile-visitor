use iced::keyboard::Modifiers;
use iced::{Event, Point, mouse};
use iced_test::simulator::Simulator;
use voile_core::session::SessionStore;

use super::harness::{Files, Harness, long_document};
use super::search::settings;
use crate::browser::Message;
use crate::browser::find::FindMessage;
use crate::browser::zoom::ZoomMessage;
use crate::editor;

const WINDOW: (f32, f32) = (1000.0, 700.0);

fn zoom(harness: &mut Harness, message: ZoomMessage, times: usize) {
    for _ in 0..times {
        harness.send(Message::Zoom(message));
    }
}

fn percent(harness: &Harness) -> u16 {
    harness.browser.zoom_level().percent()
}

fn open(contents: &str) -> (Files, Harness) {
    let files = Files::new();
    let path = files.write("a.md", contents);
    let harness = Harness::new(&[path]);
    (files, harness)
}

fn scroll_within(harness: &mut Harness, block: usize, within: f32) {
    let task = harness.loaded().page.scroll_to_block(block, within);
    harness.drive(task);
}

fn wheel(harness: &Harness, steps: &[f32]) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
    ui.point_at(Point::new(WINDOW.0 / 2.0, WINDOW.1 / 2.0));
    let events: Vec<Event> = steps
        .iter()
        .map(|&y| {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y },
            })
        })
        .collect();
    let _ = ui.simulate(events);
    ui.into_messages().collect()
}

fn zooms(messages: &[Message]) -> Vec<ZoomMessage> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Zoom(zoom) => Some(*zoom),
            _ => None,
        })
        .collect()
}

#[test]
fn steps_by_ten_percent_within_fifty_and_two_hundred() {
    let (_files, mut harness) = open("# 甲\n\n內文\n");
    assert_eq!(percent(&harness), 100);
    zoom(&mut harness, ZoomMessage::Larger, 3);
    assert_eq!(percent(&harness), 130);
    zoom(&mut harness, ZoomMessage::Larger, 20);
    assert_eq!(percent(&harness), 200);
    zoom(&mut harness, ZoomMessage::Reset, 1);
    assert_eq!(percent(&harness), 100);
    zoom(&mut harness, ZoomMessage::Smaller, 20);
    assert_eq!(percent(&harness), 50);
}

#[test]
fn the_status_bar_shows_the_zoom_and_clicking_it_resets() {
    let (_files, mut harness) = open("# 甲\n\n內文\n");
    {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        assert!(ui.find("100%").is_err());
    }
    zoom(&mut harness, ZoomMessage::Larger, 1);
    let messages: Vec<Message> = {
        let mut ui = Simulator::with_size(settings(), WINDOW, harness.browser.view());
        ui.click("110%").expect("狀態列有倍率");
        ui.into_messages().collect()
    };
    assert_eq!(zooms(&messages), [ZoomMessage::Reset]);
    for message in messages {
        harness.send(message);
    }
    assert_eq!(percent(&harness), 100);
}

#[test]
fn ctrl_wheel_zooms_and_a_plain_wheel_does_not() {
    let source = long_document("甲", &["乙"]);
    let (_files, mut harness) = open(&source);
    assert!(zooms(&wheel(&harness, &[1.0])).is_empty());
    harness.send(Message::ModifiersChanged(Modifiers::CTRL));
    assert_eq!(zooms(&wheel(&harness, &[1.0])), [ZoomMessage::Larger]);
    assert_eq!(zooms(&wheel(&harness, &[-1.0])), [ZoomMessage::Smaller]);
    assert_eq!(zooms(&wheel(&harness, &[0.5, 0.5])), [ZoomMessage::Larger]);
    for message in wheel(&harness, &[1.0, 1.0]) {
        harness.send(message);
    }
    assert_eq!(percent(&harness), 120);
    assert_eq!(harness.top_block().0, 0);
}

#[test]
fn zooming_keeps_the_block_at_the_top_of_the_view() {
    let source = long_document("甲", &["乙", "丙", "丁"]);
    let (_files, mut harness) = open(&source);
    scroll_within(&mut harness, 30, 10.0);
    let (block, within) = harness.top_block();
    assert_eq!(block, 30);
    zoom(&mut harness, ZoomMessage::Larger, 5);
    assert_eq!(percent(&harness), 150);
    let (zoomed, zoomed_within) = harness.top_block();
    assert_eq!(zoomed, 30);
    assert!(
        (zoomed_within - within * 1.5).abs() < 3.0,
        "{zoomed_within}"
    );
    zoom(&mut harness, ZoomMessage::Smaller, 8);
    assert_eq!(percent(&harness), 70);
    assert_eq!(harness.top_block().0, 30);
}

#[test]
fn other_tabs_come_back_to_the_same_block_after_zooming() {
    let files = Files::new();
    let long = long_document("甲", &["乙", "丙", "丁"]);
    let paths = [files.write("a.md", &long), files.write("b.md", &long)];
    let mut harness = Harness::new(&paths);
    let ids: Vec<_> = harness.browser.tabs.iter().map(|tab| tab.id).collect();
    harness.send(Message::TabPressed(ids[0]));
    scroll_within(&mut harness, 40, 12.0);
    harness.send(Message::TabPressed(ids[1]));
    zoom(&mut harness, ZoomMessage::Larger, 10);
    harness.send(Message::TabPressed(ids[0]));
    let (block, within) = harness.top_block();
    assert_eq!(block, 40);
    assert!((within - 24.0).abs() < 3.0, "{within}");
}

#[test]
fn find_still_scrolls_to_the_hit_after_zooming() {
    let source = long_document("甲", &["關鍵字一", "關鍵字二", "關鍵字三"]);
    let (_files, mut harness) = open(&source);
    zoom(&mut harness, ZoomMessage::Larger, 5);
    harness.send(Message::Find(FindMessage::Open));
    harness.send(Message::Find(FindMessage::Changed("關鍵字".to_owned())));
    harness.send(Message::Find(FindMessage::Step { forward: true }));
    let second = harness.heading_block("關鍵字二");
    let layout = harness.layout();
    let bounds = layout.blocks[second];
    assert!(bounds.top >= layout.scroll_y, "{layout:?}");
    assert!(bounds.top + bounds.height <= layout.scroll_y + layout.viewport_height);
}

#[test]
fn the_editor_text_grows_with_the_zoom() {
    let (_files, mut harness) = open("第一段\n\n第二段\n");
    let block = harness.loaded().document.blocks()[1].id();
    let open_block = editor::Message::Open {
        block,
        at: Point::ORIGIN,
        size: iced::Size::new(100.0, 20.0),
    };
    harness.send(Message::Editor(open_block.clone()));
    let normal = harness.input_method_cursor().expect("編輯框聚焦").height;
    harness.send(Message::Editor(editor::Message::Close));
    zoom(&mut harness, ZoomMessage::Larger, 5);
    harness.send(Message::Editor(open_block));
    let large = harness.input_method_cursor().expect("編輯框聚焦").height;
    assert!((large - normal * 1.5).abs() < 2.0, "{normal} → {large}");
}

#[test]
fn the_zoom_is_saved_in_the_session_and_restored() {
    let files = Files::new();
    let path = files.write("a.md", "# 甲\n");
    let session = files.path("config/session.json");
    let drafts = files.path("config/drafts");
    let mut first = Harness::with_stores(std::slice::from_ref(&path), &drafts, Some(&session));
    zoom(&mut first, ZoomMessage::Larger, 3);
    first.send(Message::CloseRequested);
    drop(first);
    let stored = SessionStore::new(session.clone()).load().unwrap().unwrap();
    assert_eq!(stored.zoom, Some(130));
    let mut second = Harness::with_stores(&[], &drafts, Some(&session));
    assert_eq!(percent(&second), 130);
    zoom(&mut second, ZoomMessage::Reset, 1);
    second.send(Message::CloseRequested);
    let stored = SessionStore::new(session).load().unwrap().unwrap();
    assert_eq!(stored.zoom, None);
}
