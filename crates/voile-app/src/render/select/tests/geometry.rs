use iced::Rectangle;
use iced::advanced::graphics::text::cosmic_text::{Attrs, Buffer, Metrics, Shaping};
use iced::advanced::graphics::text::font_system;

use crate::render::select::geometry::highlights;

const WIDTH: f32 = 400.0;

fn buffer(text: &str) -> Buffer {
    let mut fonts = font_system().write().expect("字型系統沒有被鎖住");
    let fonts = fonts.raw();
    let mut buffer = Buffer::new(fonts, Metrics::new(16.0, 20.0));
    buffer.set_size(fonts, Some(WIDTH), None);
    buffer.set_text(fonts, text, &Attrs::new(), Shaping::Advanced, None);
    buffer
}

fn right(rect: &Rectangle) -> f32 {
    rect.x + rect.width
}

fn reaches_the_edge(rect: &Rectangle) -> bool {
    (right(rect) - WIDTH).abs() < 0.5
}

#[test]
fn a_selection_across_a_line_break_fills_to_the_right_edge() {
    let buffer = buffer("ab\ncd");
    let rects = highlights(&buffer, 1, 4, WIDTH);
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert!(reaches_the_edge(&rects[0]), "{rects:?}");
    assert!(!reaches_the_edge(&rects[1]), "{rects:?}");
    assert!(rects[1].x.abs() < 0.5);
}

#[test]
fn a_selection_within_one_line_stays_on_the_text() {
    let buffer = buffer("abcd\nef");
    let rects = highlights(&buffer, 1, 3, WIDTH);
    assert_eq!(rects.len(), 1);
    assert!(!reaches_the_edge(&rects[0]));
}

#[test]
fn a_selection_that_continues_into_the_next_piece_fills_the_last_line() {
    let buffer = buffer("ab\ncd");
    let rects = highlights(&buffer, 4, usize::MAX, WIDTH);
    assert_eq!(rects.len(), 1, "{rects:?}");
    assert!(reaches_the_edge(&rects[0]));
    let whole = highlights(&buffer, 0, usize::MAX, WIDTH);
    assert_eq!(whole.len(), 2);
    assert!(whole.iter().all(reaches_the_edge), "{whole:?}");
}

#[test]
fn empty_lines_inside_a_selection_are_filled() {
    let buffer = buffer("a\n\nb");
    let rects = highlights(&buffer, 0, 4, WIDTH);
    assert_eq!(rects.len(), 3, "{rects:?}");
    assert!(rects[1].x.abs() < 0.5 && reaches_the_edge(&rects[1]));
}

#[test]
fn starting_at_a_line_end_fills_only_the_rest_of_that_line() {
    let buffer = buffer("ab\ncd");
    let rects = highlights(&buffer, 2, 4, WIDTH);
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert!(rects[0].x > 0.0 && reaches_the_edge(&rects[0]));
}

#[test]
fn nothing_is_drawn_for_an_empty_selection() {
    let buffer = buffer("ab");
    assert_eq!(highlights(&buffer, 1, 1, WIDTH), Vec::<Rectangle>::new());
    assert_eq!(highlights(&buffer, 2, 1, WIDTH), Vec::<Rectangle>::new());
}
