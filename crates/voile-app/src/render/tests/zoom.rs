use std::time::{Duration, Instant};

use iced::{Event, Point, Rectangle, Settings, mouse, window};
use iced_test::simulator::{self, Simulator};

use super::page;
use crate::render::select::Selection;
use crate::render::{DEFAULT_FONT, Message, Page, Zoom};

const WINDOW: (f32, f32) = (1800.0, 900.0);

fn settings() -> Settings {
    Settings {
        default_font: DEFAULT_FONT,
        fonts: crate::render::bundled_fonts(),
        ..Settings::default()
    }
}

fn zoom(percent: u16) -> Zoom {
    Zoom::from_percent(percent)
}

fn bounds(page: &Page, index: usize, zoom: Zoom) -> Rectangle {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view_at(zoom));
    let id = page.container_id(index).cloned().expect("區塊有容器 Id");
    ui.find(id).expect("找得到區塊容器").bounds()
}

fn run(page: &Page, zoom: Zoom, at: Point, events: Vec<Event>) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view_at(zoom));
    ui.point_at(at);
    let _ = ui.simulate(events);
    ui.into_messages().collect()
}

fn press() -> Event {
    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
}

fn release() -> Event {
    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
}

fn moved(to: Point) -> Event {
    Event::Mouse(mouse::Event::CursorMoved { position: to })
}

fn last_selection(messages: &[Message]) -> Option<Selection> {
    messages.iter().rev().find_map(|message| match message {
        Message::Select(selection) => *selection,
        _ => None,
    })
}

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= expected * 0.08 + 2.0
}

#[test]
fn text_spacing_and_indent_grow_with_the_zoom() {
    let page = page("第一段文字\n\n第二段文字\n\n- 清單項目\n");
    let normal = [0, 1, 2].map(|index| bounds(&page, index, Zoom::DEFAULT));
    let large = [0, 1, 2].map(|index| bounds(&page, index, zoom(150)));
    assert!(close(large[0].height, normal[0].height * 1.5), "{large:?}");
    let gap = |blocks: &[Rectangle; 3]| blocks[1].y - (blocks[0].y + blocks[0].height);
    assert!(close(gap(&large), gap(&normal) * 1.5), "{large:?}");
    let small = bounds(&page, 0, zoom(50));
    assert!(close(small.height, normal[0].height * 0.5), "{small:?}");
}

#[test]
fn the_reading_column_widens_with_the_zoom() {
    let source = "很長的段落".repeat(60);
    let page = page(&source);
    let normal = bounds(&page, 0, Zoom::DEFAULT);
    let large = bounds(&page, 0, zoom(150));
    assert!(
        close(large.width, normal.width * 1.5),
        "{normal:?} {large:?}"
    );
}

#[test]
fn links_are_still_hit_at_one_hundred_fifty_percent() {
    let page = page("[另一份文件](./other.md) 之後的文字");
    let block = bounds(&page, 0, zoom(150));
    let messages = run(
        &page,
        zoom(150),
        Point::new(block.x + 50.0, block.y + 15.0),
        simulator::click().collect(),
    );
    assert!(messages.contains(&Message::LinkClicked("./other.md".to_owned())));
    let missed = run(
        &page,
        zoom(150),
        Point::new(block.x + 200.0, block.y + 15.0),
        simulator::click().collect(),
    );
    assert!(!missed.contains(&Message::LinkClicked("./other.md".to_owned())));
}

#[test]
fn task_checkboxes_are_still_hit_at_one_hundred_fifty_percent() {
    let page = page("- [ ] 待辦\n");
    let block = bounds(&page, 0, zoom(150));
    let messages = run(
        &page,
        zoom(150),
        Point::new(block.x + 12.0, block.y + 19.0),
        simulator::click().collect(),
    );
    assert_eq!(messages, [Message::ToggleTask { block: 0, at: 3 }]);
}

#[test]
fn dragging_selects_the_same_text_at_two_hundred_percent() {
    let mut page = page("選取這一段**粗體**文字 and English\n\n第二段");
    let first = bounds(&page, 0, zoom(200));
    let second = bounds(&page, 1, zoom(200));
    let from = Point::new(first.x + 1.0, first.y + 20.0);
    let to = Point::new(second.x + 700.0, second.y + 20.0);
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view_at(zoom(200)));
    ui.point_at(from);
    let _ = ui.simulate([press()]);
    ui.point_at(to);
    let _ = ui.simulate([moved(to), release()]);
    let messages: Vec<Message> = ui.into_messages().collect();
    page.set_selection(last_selection(&messages));
    assert_eq!(
        page.selected_text().as_deref(),
        Some("選取這一段粗體文字 and English\n第二段")
    );
}

#[test]
fn table_columns_and_padding_scale_with_the_zoom() {
    let source = "| 名稱 | 說明 |\n|----|----|\n| [甲](./a.md) | 第一列的內容 |\n";
    let page = page(source);
    let normal = bounds(&page, 0, Zoom::DEFAULT);
    let large = bounds(&page, 0, zoom(150));
    assert!(
        close(large.height, normal.height * 1.5),
        "{normal:?} {large:?}"
    );
    let header_row = normal.height / 2.0;
    let link = Point::new(large.x + 16.0 * 1.5, large.y + header_row * 1.5 + 18.0);
    let messages = run(&page, zoom(150), link, simulator::click().collect());
    assert!(
        messages.contains(&Message::LinkClicked("./a.md".to_owned())),
        "{messages:?}"
    );
}

#[test]
fn dragging_past_the_bottom_edge_still_scrolls_when_zoomed() {
    let source = "第一段\n\n".repeat(80);
    let page = page(&source);
    let first = bounds(&page, 0, zoom(150));
    let from = Point::new(first.x + 1.0, first.y + 15.0);
    let below = Point::new(first.x + 40.0, WINDOW.1 + 60.0);
    let start = Instant::now();
    let frame = |after: u64| {
        Event::Window(window::Event::RedrawRequested(
            start + Duration::from_millis(after),
        ))
    };
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view_at(zoom(150)));
    ui.point_at(from);
    let _ = ui.simulate([press()]);
    ui.point_at(below);
    let _ = ui.simulate([moved(below), frame(0), frame(500), frame(1000), release()]);
    let messages: Vec<Message> = ui.into_messages().collect();
    let reached = last_selection(&messages).map_or(0, |selection| selection.focus.key.block);
    assert!(reached > 20, "{reached}");
}
