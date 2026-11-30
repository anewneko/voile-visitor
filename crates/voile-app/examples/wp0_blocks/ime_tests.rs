use std::path::PathBuf;

use iced::widget::Id;
use iced::{Point, Settings};
use iced_test::core::input_method::InputMethod;
use iced_test::core::{Event, mouse, time, window};
use iced_test::runtime::user_interface::State;
use iced_test::simulator::Simulator;

use crate::harness::{Harness, WINDOW};
use crate::{App, DEFAULT_FONT, EDITOR_ID, Message, sample};

fn editor_bounds(app: &App) -> iced::Rectangle {
    let settings = Settings {
        default_font: DEFAULT_FONT,
        ..Settings::default()
    };
    let mut ui = Simulator::with_size(settings, WINDOW, app.view());
    ui.find(Id::from(EDITOR_ID)).expect("編輯器存在").bounds()
}

fn requested_ime_cursor(state: Option<State>) -> iced::Rectangle {
    match state {
        Some(State::Updated {
            input_method: InputMethod::Enabled { cursor, .. },
            ..
        }) => cursor,
        other => panic!("編輯器聚焦時應要求啟用輸入法，實際為 {other:?}"),
    }
}

#[test]
fn ime_cursor_area_follows_scrolled_block_editor() {
    let source = sample::generate(1_000);
    let mut app = App::with_document(PathBuf::from("big.md"), source.clone(), source);
    let _ = app.update(Message::Edit(app.blocks.len() / 2));
    let bounds = editor_bounds(&app);
    assert!(bounds.y > WINDOW.height * 5.0, "編輯區塊在畫面外很遠處");

    let scroll_by = bounds.y - 300.0;
    let mut harness = Harness::new();
    let _ = harness.frame(&app, &[]);
    let _ = harness.frame(
        &app,
        &[Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels {
                x: 0.0,
                y: -scroll_by,
            },
        })],
    );
    harness.focus(&app, EDITOR_ID);
    let redraw = Event::Window(window::Event::RedrawRequested(time::Instant::now()));
    let cursor = requested_ime_cursor(harness.frame(&app, &[redraw]).state);

    let expected = Point::new(bounds.x, bounds.y - scroll_by);
    assert!(
        (cursor.y - expected.y).abs() < 40.0 && cursor.y < WINDOW.height,
        "輸入法游標區 {cursor:?} 應在畫面內、編輯器左上角 {expected:?} 附近"
    );
    assert!((cursor.x - expected.x).abs() < 40.0);
}
