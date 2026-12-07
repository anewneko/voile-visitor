use std::fmt::Write;

use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{Outcome, black_box, scrollable};
use iced::widget::operation::AbsoluteOffset;
use iced::{Event, Pixels, Point, Size, mouse};
use iced_test::core::clipboard;
use iced_test::core::renderer::Headless;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::page;
use crate::render::{DEFAULT_FONT, Page, PageLayout};

const WINDOW: Size = Size::new(1000.0, 800.0);

struct Harness {
    renderer: iced::Renderer,
    cache: Cache,
}

impl Harness {
    fn new() -> Self {
        let renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
            .expect("可建立無視窗渲染器");
        Self {
            renderer,
            cache: Cache::new(),
        }
    }

    fn run(&mut self, page: &Page, events: &[Event], scroll_to: Option<f32>) -> PageLayout {
        let mut ui = UserInterface::build(
            page.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        if !events.is_empty() {
            let cursor = mouse::Cursor::Available(Point::new(500.0, 400.0));
            let mut messages = Vec::new();
            let _ = ui.update(
                events,
                cursor,
                &mut self.renderer,
                &mut clipboard::Null,
                &mut messages,
            );
        }
        if let Some(y) = scroll_to {
            let mut scroll = scrollable::scroll_to::<()>(
                page.scroll_id.clone(),
                AbsoluteOffset {
                    x: None,
                    y: Some(y),
                },
            );
            ui.operate(&self.renderer, &mut scroll);
        }
        let mut measure = page.measure_operation();
        ui.operate(&self.renderer, &mut black_box(&mut measure));
        self.cache = ui.into_cache();
        match measure.finish() {
            Outcome::Some(layout) => layout,
            _ => panic!("量測應有結果"),
        }
    }
}

fn long_page() -> Page {
    let mut source = String::new();
    for index in 0..60 {
        let _ = write!(
            source,
            "第 {index} 段：區塊位置測試，文字長度足以佔一行。\n\n"
        );
    }
    page(&source)
}

#[test]
fn measured_blocks_are_ordered_in_content_coordinates() {
    let page = long_page();
    let layout = Harness::new().run(&page, &[], None);
    assert_eq!(layout.blocks.len(), page.len());
    assert!(layout.scroll_y.abs() < f32::EPSILON);
    assert!((layout.viewport_height - WINDOW.height).abs() < 1.0);
    for pair in layout.blocks.windows(2) {
        assert!(pair[0].height > 0.0);
        assert!(pair[1].top >= pair[0].top + pair[0].height);
    }
    assert_eq!(layout.top_block().map(|(index, _)| index), Some(0));
}

#[test]
fn scrolling_changes_top_block_but_not_block_positions() {
    let page = long_page();
    let mut harness = Harness::new();
    let before = harness.run(&page, &[], None);
    let wheel = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -10.0 },
    });
    let after = harness.run(&page, &[wheel], None);
    assert!(after.scroll_y > 0.0, "應已捲動：{}", after.scroll_y);
    assert_eq!(before.blocks, after.blocks);
    let (index, offset) = after.top_block().expect("有頂端區塊");
    assert!(index > 0);
    let block = after.blocks[index];
    assert!(offset >= 0.0 && offset < block.height + 14.0);
    assert!((block.top + offset - after.scroll_y).abs() < 0.01);
}

#[test]
fn scrolling_to_a_block_offset_restores_it_at_the_top() {
    let page = long_page();
    let mut harness = Harness::new();
    let layout = harness.run(&page, &[], None);
    let target = layout.offset_of(20, 5.0).expect("第 20 個區塊存在");
    let restored = harness.run(&page, &[], Some(target));
    let (index, offset) = restored.top_block().expect("有頂端區塊");
    assert_eq!(index, 20);
    assert!(
        (offset - 5.0).abs() < 0.5,
        "區塊內偏移應約為 5，實際 {offset}"
    );
    assert_eq!(layout.offset_of(page.len(), 0.0), None);
}
