use std::time::{Duration, Instant};

use iced::keyboard::{self, Modifiers};
use iced::widget::mouse_area;
use iced::{Element, Event, Point, mouse, window};
use iced_test::simulator::Simulator;

use super::{WINDOW, block_bounds, page, select, settings, spot};
use crate::render::select::Selection;
use crate::render::select::gesture::CLICK_DELAY;
use crate::render::{Message, Page};

const CLICKED: &str = "區塊收到點擊";

fn view(page: &Page) -> Element<'_, Message> {
    page.view_with(
        |message| message,
        |_, _, rendered| {
            mouse_area(rendered)
                .on_release(Message::LinkClicked(CLICKED.to_owned()))
                .into()
        },
    )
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

fn frame(at: Instant) -> Event {
    Event::Window(window::Event::RedrawRequested(at))
}

fn shift(held: bool) -> Event {
    let modifiers = if held {
        Modifiers::SHIFT
    } else {
        Modifiers::empty()
    };
    Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers))
}

fn run(page: &Page, at: Point, events: Vec<Event>) -> Vec<Message> {
    let mut ui = Simulator::with_size(settings(), WINDOW, view(page));
    ui.point_at(at);
    let _ = ui.simulate(events);
    ui.into_messages().collect()
}

fn clicked(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|message| *message == Message::LinkClicked(CLICKED.to_owned()))
}

fn selections(messages: &[Message]) -> Vec<Option<Selection>> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Select(selection) => Some(*selection),
            _ => None,
        })
        .collect()
}

fn later() -> Event {
    frame(Instant::now() + Duration::from_secs(10))
}

#[test]
fn a_single_click_reaches_the_block_only_after_the_click_delay() {
    let page = page("第一段文字\n");
    let bounds = block_bounds(&page, 0);
    let at = Point::new(bounds.x + 20.0, bounds.y + 10.0);
    let before = Instant::now() + CLICK_DELAY - Duration::from_millis(1);
    let waiting = run(&page, at, vec![press(), release(), frame(before)]);
    assert!(!clicked(&waiting), "{waiting:?}");

    let mut ui = Simulator::with_size(settings(), WINDOW, view(&page));
    ui.point_at(at);
    let _ = ui.simulate([press(), release()]);
    let _ = ui.simulate([frame(Instant::now() + CLICK_DELAY)]);
    let settled: Vec<Message> = ui.into_messages().collect();
    assert!(clicked(&settled), "{settled:?}");
}

#[test]
fn double_clicking_selects_a_word_and_never_clicks_the_block() {
    let mut page = page("今天很開心，hello world\n");
    let bounds = block_bounds(&page, 0);
    let at = Point::new(bounds.x + 20.0, bounds.y + 10.0);
    let messages = run(
        &page,
        at,
        vec![press(), release(), press(), release(), later()],
    );
    assert!(!clicked(&messages), "{messages:?}");
    let selection = selections(&messages).into_iter().flatten().last();
    page.set_selection(selection);
    assert_eq!(page.selected_text().as_deref(), Some("今天很開心"));
}

#[test]
fn triple_clicking_selects_the_whole_paragraph() {
    let mut page = page("第一段 with words，還有標點。\n\n第二段\n");
    let bounds = block_bounds(&page, 0);
    let at = Point::new(bounds.x + 20.0, bounds.y + 10.0);
    let messages = run(
        &page,
        at,
        vec![
            press(),
            release(),
            press(),
            release(),
            press(),
            release(),
            later(),
        ],
    );
    assert!(!clicked(&messages), "{messages:?}");
    let selection = selections(&messages).into_iter().flatten().last();
    page.set_selection(selection);
    assert_eq!(
        page.selected_text().as_deref(),
        Some("第一段 with words，還有標點。")
    );
}

#[test]
fn shift_clicking_extends_the_current_selection() {
    let mut page = page("第一段文字\n\n第二段文字\n");
    select(&mut page, spot(0, 0, 3), spot(0, 0, 6));
    let second = block_bounds(&page, 1);
    let at = Point::new(second.x + 1.0, second.y + 10.0);
    let messages = run(&page, at, vec![shift(true), press(), release(), later()]);
    assert!(!clicked(&messages), "{messages:?}");
    let selection = selections(&messages).into_iter().flatten().last();
    assert_eq!(
        selection,
        Some(Selection {
            anchor: spot(0, 0, 3),
            focus: spot(1, 0, 0),
        })
    );
}

#[test]
fn shift_clicking_without_a_selection_starts_from_the_last_click() {
    let mut page = page("第一段文字\n\n第二段文字\n");
    let first = block_bounds(&page, 0);
    let second = block_bounds(&page, 1);
    let mut ui = Simulator::with_size(settings(), WINDOW, view(&page));
    ui.point_at(Point::new(first.x + 1.0, first.y + 10.0));
    let _ = ui.simulate([press(), release(), later()]);
    ui.point_at(Point::new(second.x + 700.0, second.y + 10.0));
    let _ = ui.simulate([shift(true), press(), release(), shift(false), later()]);
    let messages: Vec<Message> = ui.into_messages().collect();
    let selection = selections(&messages).into_iter().flatten().last();
    page.set_selection(selection);
    assert_eq!(
        page.selected_text().as_deref(),
        Some("第一段文字\n第二段文字")
    );
}

#[test]
fn dragging_past_the_bottom_edge_keeps_scrolling_and_extending() {
    let source = "第一段\n\n".repeat(80);
    let page = page(&source);
    let first = block_bounds(&page, 0);
    let from = Point::new(first.x + 1.0, first.y + 10.0);
    let below = Point::new(first.x + 40.0, WINDOW.1 + 60.0);
    let start = Instant::now();
    let mut ui = Simulator::with_size(settings(), WINDOW, view(&page));
    ui.point_at(from);
    let _ = ui.simulate([press()]);
    ui.point_at(below);
    let _ = ui.simulate([moved(below)]);
    let before = ui.into_messages().collect::<Vec<_>>();
    let reached = |messages: &[Message]| {
        selections(messages)
            .into_iter()
            .flatten()
            .map(|selection| selection.focus.key.block)
            .max()
            .unwrap_or(0)
    };
    let mut ui = Simulator::with_size(settings(), WINDOW, view(&page));
    ui.point_at(from);
    let _ = ui.simulate([press()]);
    ui.point_at(below);
    let _ = ui.simulate([
        moved(below),
        frame(start),
        frame(start + Duration::from_millis(500)),
        frame(start + Duration::from_millis(1000)),
        release(),
    ]);
    let after = ui.into_messages().collect::<Vec<_>>();
    assert!(reached(&before) > 0, "{before:?}");
    assert!(
        reached(&after) > reached(&before) + 10,
        "{} → {}",
        reached(&before),
        reached(&after)
    );
}

#[test]
fn clicking_a_link_opens_it_without_waiting() {
    let page = page("[另一份](b.md) 後面的文字\n");
    let bounds = block_bounds(&page, 0);
    let messages = run(
        &page,
        Point::new(bounds.x + 6.0, bounds.y + 10.0),
        vec![press(), release()],
    );
    assert!(messages.contains(&Message::LinkClicked("b.md".to_owned())));
}
