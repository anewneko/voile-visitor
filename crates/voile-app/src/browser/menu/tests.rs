use iced::{Point, Rectangle, Size};

use super::popup::{Placement, place};

const WINDOW: Size = Size::new(1000.0, 700.0);

#[test]
fn below_end_lines_up_the_right_edges_under_the_anchor() {
    let anchor = Rectangle::new(Point::new(900.0, 40.0), Size::new(40.0, 28.0));
    let at = place(Placement::BelowEnd, anchor, Size::new(248.0, 300.0), WINDOW);
    assert_eq!(at, Point::new(692.0, 72.0));
}

#[test]
fn popups_stay_inside_the_window() {
    let anchor = Rectangle::new(Point::ORIGIN, Size::ZERO);
    let panel = Size::new(248.0, 300.0);
    assert_eq!(
        place(
            Placement::At(Point::new(900.0, 650.0)),
            anchor,
            panel,
            WINDOW
        ),
        Point::new(752.0, 400.0)
    );
    assert_eq!(
        place(Placement::At(Point::new(-5.0, 10.0)), anchor, panel, WINDOW),
        Point::new(0.0, 10.0)
    );
    assert_eq!(
        place(
            Placement::At(Point::new(50.0, 50.0)),
            anchor,
            Size::new(1200.0, 900.0),
            WINDOW
        ),
        Point::ORIGIN
    );
}
