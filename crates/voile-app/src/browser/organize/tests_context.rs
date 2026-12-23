use std::fmt::Write;

use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{Outcome, black_box};
use iced::{Event, Pixels, Point, Size, mouse};
use iced_test::core::clipboard;
use iced_test::core::renderer::Headless;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::context::{block_at, chosen_blocks};
use super::context_area;
use crate::render::{self, BlockBounds, DEFAULT_FONT, Page, PageLayout, PieceKey, Selection, Spot};

const WINDOW: Size = Size::new(1000.0, 800.0);

#[derive(Debug)]
enum Seen {
    Page(render::Message),
    Right(f32),
}

fn layout(scroll_y: f32, tops: &[f32]) -> PageLayout {
    PageLayout {
        scroll_y,
        viewport_height: 600.0,
        blocks: tops
            .iter()
            .map(|&top| BlockBounds { top, height: 30.0 })
            .collect(),
    }
}

#[test]
fn the_block_under_the_cursor_counts_the_scroll_and_the_gaps() {
    let page = layout(100.0, &[20.0, 60.0, 100.0, 140.0]);
    assert_eq!(block_at(&page, 0.0), Some(2));
    assert_eq!(block_at(&page, -90.0), Some(0));
    assert_eq!(block_at(&page, -35.0), Some(1));
    assert_eq!(block_at(&page, 38.0), Some(2));
    assert_eq!(block_at(&page, 60.0), Some(3));
    assert_eq!(block_at(&page, 80.0), None);
    assert_eq!(block_at(&layout(0.0, &[]), 10.0), None);
}

#[test]
fn a_right_click_inside_the_selection_moves_the_whole_selection() {
    assert_eq!(chosen_blocks(Some(2..5), Some(3)), Some(2..5));
    assert_eq!(chosen_blocks(Some(2..5), Some(7)), Some(7..8));
    assert_eq!(chosen_blocks(Some(2..5), None), Some(2..5));
    assert_eq!(chosen_blocks(None, Some(1)), Some(1..2));
    assert_eq!(chosen_blocks(None, None), None);
}

fn spot(block: usize) -> Spot {
    Spot {
        key: PieceKey { block, piece: 0 },
        offset: 0,
    }
}

fn view(page: &Page) -> iced::Element<'_, Seen> {
    context_area(page.view().map(Seen::Page), true, |_, y| Seen::Right(y)).into()
}

fn measured(
    ui: &mut UserInterface<'_, Seen, iced::Theme, iced::Renderer>,
    page: &Page,
    renderer: &iced::Renderer,
) -> PageLayout {
    let mut measure = page.measure_operation();
    ui.operate(renderer, &mut black_box(&mut measure));
    match measure.finish() {
        Outcome::Some(layout) => layout,
        _ => panic!("量測應有結果"),
    }
}

#[test]
fn a_right_click_reaches_the_menu_without_clearing_the_selection() {
    let mut source = String::new();
    for index in 0..40 {
        let _ = write!(source, "第 {index} 段文字\n\n");
    }
    let mut page = Page::new(
        &voile_core::document::Document::new(&source),
        &crate::theme::theme(false),
    );
    page.set_selection(Some(Selection {
        anchor: spot(10),
        focus: spot(12),
    }));
    let mut renderer = block_on(iced::Renderer::new(DEFAULT_FONT, Pixels(16.0), None))
        .expect("可建立無視窗渲染器");
    let mut ui = UserInterface::build(view(&page), WINDOW, Cache::new(), &mut renderer);
    let mut messages = Vec::new();
    let _ = ui.update(
        &[Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -300.0 },
        })],
        mouse::Cursor::Available(Point::new(500.0, 400.0)),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    let mut ui = UserInterface::build(view(&page), WINDOW, ui.into_cache(), &mut renderer);
    let layout = measured(&mut ui, &page, &renderer);
    assert!(layout.scroll_y > 0.0, "應已捲動");
    let target = layout
        .blocks
        .iter()
        .position(|block| block.top - layout.scroll_y > 200.0)
        .expect("視窗內有區塊");
    let block = layout.blocks[target];
    let y = block.top + block.height / 2.0 - layout.scroll_y;
    messages.clear();
    let _ = ui.update(
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Right,
        ))],
        mouse::Cursor::Available(Point::new(500.0, y)),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    let clicked = messages.iter().find_map(|seen| match seen {
        Seen::Right(y) => Some(*y),
        Seen::Page(_) => None,
    });
    assert_eq!(clicked.and_then(|y| block_at(&layout, y)), Some(target));
    assert!(
        !messages
            .iter()
            .any(|seen| matches!(seen, Seen::Page(render::Message::Select(_)))),
        "右鍵不應改變選取：{messages:?}"
    );
}
