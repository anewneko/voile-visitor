use iced::{Event, Point, mouse};
use iced_test::simulator::{self, Simulator};

use super::{MIXED, WINDOW, block_bounds, page, select, settings, spot};
use crate::render::select::Selection;
use crate::render::{Message, Page};

fn drag(page: &Page, from: Point, to: Point) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    ui.point_at(from);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    ui.point_at(to);
    let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: to })]);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);
    ui.into_messages().collect()
}

fn dragged_text(page: &mut Page, from: Point, to: Point) -> Option<String> {
    let messages = drag(page, from, to);
    let selection = last_selection(&messages);
    page.set_selection(selection);
    page.selected_text()
}

fn last_selection(messages: &[Message]) -> Option<Selection> {
    messages.iter().rev().find_map(|message| match message {
        Message::Select(selection) => *selection,
        _ => None,
    })
}

#[test]
fn dragging_across_a_paragraph_selects_its_rendered_text() {
    let mut page = page("選取這一段**粗體**文字 and English");
    let bounds = block_bounds(&page, 0);
    let messages = drag(
        &page,
        Point::new(bounds.x + 1.0, bounds.y + 10.0),
        Point::new(bounds.x + 700.0, bounds.y + 10.0),
    );
    let selection = last_selection(&messages).expect("拖曳後應有選取");
    assert_eq!(selection.anchor, spot(0, 0, 0));
    page.set_selection(Some(selection));
    assert_eq!(
        page.selected_text().as_deref(),
        Some("選取這一段粗體文字 and English")
    );
}

#[test]
fn dragging_across_blocks_selects_every_block_in_between() {
    let mut page = page("第一段文字\n\n第二段文字\n\n第三段文字\n");
    let first = block_bounds(&page, 0);
    let last = block_bounds(&page, 2);
    let text = dragged_text(
        &mut page,
        Point::new(first.x + 1.0, first.y + 10.0),
        Point::new(last.x + 20.0, last.y + 10.0),
    );
    assert_eq!(text.as_deref(), Some("第一段文字\n第二段文字\n第"));
}

#[test]
fn dragging_upwards_selects_the_same_text() {
    let mut page = page("第一段文字\n\n第二段文字\n");
    let first = block_bounds(&page, 0);
    let second = block_bounds(&page, 1);
    let text = dragged_text(
        &mut page,
        Point::new(second.x + 700.0, second.y + 10.0),
        Point::new(first.x + 1.0, first.y + 10.0),
    );
    assert_eq!(text.as_deref(), Some("第一段文字\n第二段文字"));
}

#[test]
fn dragging_along_a_table_row_copies_cells_with_tabs() {
    let mut page = page(MIXED);
    let table = block_bounds(&page, 4);
    let text = dragged_text(
        &mut page,
        Point::new(table.x + 13.0, table.y + 16.0),
        Point::new(table.x + 900.0, table.y + 16.0),
    );
    assert_eq!(text.as_deref(), Some("甲\t乙"));
}

#[test]
fn dragging_through_a_code_block_keeps_its_lines() {
    let mut page = page(MIXED);
    let code = block_bounds(&page, 5);
    let text = dragged_text(
        &mut page,
        Point::new(code.x + 17.0, code.y + 16.0),
        Point::new(code.x + 400.0, code.y + 12.0 + 14.0 * 1.45 * 1.5),
    );
    assert_eq!(text.as_deref(), Some("fn main() {}\nlet x = 1;"));
}

#[test]
fn dragging_inside_quote_and_list_selects_their_text() {
    let mut page = page(MIXED);
    let list = block_bounds(&page, 2);
    let quote = block_bounds(&page, 3);
    let text = dragged_text(
        &mut page,
        Point::new(list.x + 25.0, list.y + 12.0),
        Point::new(quote.x + 900.0, quote.y + quote.height - 8.0),
    );
    assert_eq!(
        text.as_deref(),
        Some("項目一\n待辦二\n巢狀三\n引言一\n引言二")
    );
}

#[test]
fn a_small_wiggle_is_still_a_click() {
    let page = page("[連結](./a.md) 與文字");
    let bounds = block_bounds(&page, 0);
    let messages = drag(
        &page,
        Point::new(bounds.x + 6.0, bounds.y + 10.0),
        Point::new(bounds.x + 8.0, bounds.y + 11.0),
    );
    assert_eq!(messages, [Message::LinkClicked("./a.md".to_owned())]);
}

#[test]
fn clicking_text_clears_an_existing_selection() {
    let mut page = page("第一段文字\n");
    select(&mut page, spot(0, 0, 0), spot(0, 0, 6));
    let bounds = block_bounds(&page, 0);
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    ui.point_at(Point::new(bounds.x + 6.0, bounds.y + 10.0));
    let _ = ui.simulate(simulator::click());
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [Message::Select(None)]);
}

#[test]
fn clicking_a_task_checkbox_asks_to_toggle_it() {
    let source = "- [ ] 待辦\n";
    let page = page(source);
    let bounds = block_bounds(&page, 0);
    let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
    ui.point_at(Point::new(bounds.x + 8.0, bounds.y + 12.8));
    let _ = ui.simulate(simulator::click());
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages, [Message::ToggleTask { block: 0, at: 3 }]);
}

#[test]
#[ignore = "產生截圖供人工檢視：cargo test -p voile-app selection_snapshots -- --ignored --nocapture"]
fn selection_snapshots() {
    let dir = std::env::temp_dir().join("voile-wpm-snapshots");
    let _ = std::fs::remove_dir_all(&dir);
    let wrapped = format!(
        "{}\n\n```\nfn main() {{\n\n    let x = 1;\n}}\n```\n",
        "很長的段落會自動換行，".repeat(12)
    );
    let samples = [
        ("mixed", MIXED, spot(1, 0, 3), spot(5, 0, 16)),
        ("wrapped", wrapped.as_str(), spot(0, 0, 9), spot(1, 0, 20)),
    ];
    for (name, theme) in [
        ("light", crate::theme::theme(false)),
        ("dark", crate::theme::theme(true)),
    ] {
        for (sample, source, anchor, focus) in samples {
            let mut page = Page::new(&voile_core::document::Document::new(source), &theme);
            select(&mut page, anchor, focus);
            let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
            let snapshot = ui.snapshot(&theme).expect("可截圖");
            let file = dir.join(format!("selection-{sample}-{name}.png"));
            assert!(snapshot.matches_image(file).expect("可寫入"));
        }
    }
    eprintln!("截圖：{}", dir.display());
}
#[test]
#[ignore = "量測效能：cargo test --release -p voile-app perf -- --ignored --nocapture"]
fn perf_dragging_over_a_long_page() {
    for times in [1, 10, 100] {
        let source = crate::render::tests::SAMPLE.repeat(times);
        let page = page(&source);
        let first = block_bounds(&page, 0);
        let mut ui = Simulator::with_size(settings(), WINDOW, page.view());
        ui.point_at(Point::new(first.x + 1.0, first.y + 10.0));
        let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        let rounds: u32 = 20;
        let start = std::time::Instant::now();
        for round in 0..rounds {
            let to = Point::new(300.0 + f32::from(u8::try_from(round).unwrap()), 600.0);
            ui.point_at(to);
            let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: to })]);
        }
        let lines = source.lines().count();
        println!("{lines} 行：拖曳時每次移動 {:?}", start.elapsed() / rounds);
    }
}
