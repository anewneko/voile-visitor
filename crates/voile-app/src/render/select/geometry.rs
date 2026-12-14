use iced::advanced::graphics::text::cosmic_text::{Affinity, Buffer, Cursor};
use iced::{Point, Rectangle, Size};

pub(super) fn text_len(buffer: &Buffer) -> usize {
    let lines = buffer.lines.len();
    buffer
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let ending = if index + 1 < lines {
                line.ending().as_str().len()
            } else {
                0
            };
            line.text().len() + ending
        })
        .sum()
}

pub(super) fn offset_of(buffer: &Buffer, cursor: Cursor) -> usize {
    let before: usize = buffer
        .lines
        .iter()
        .take(cursor.line)
        .map(|line| line.text().len() + line.ending().as_str().len())
        .sum();
    let within = buffer
        .lines
        .get(cursor.line)
        .map_or(0, |line| cursor.index.min(line.text().len()));
    before + within
}

fn cursor_at(buffer: &Buffer, offset: usize, affinity: Affinity) -> Cursor {
    let mut start = 0;
    for (index, line) in buffer.lines.iter().enumerate() {
        let end = start + line.text().len();
        if offset <= end {
            return Cursor::new_with_affinity(index, offset.saturating_sub(start), affinity);
        }
        start = end + line.ending().as_str().len();
    }
    let last = buffer.lines.len().saturating_sub(1);
    let length = buffer.lines.last().map_or(0, |line| line.text().len());
    Cursor::new_with_affinity(last, length, affinity)
}

pub(super) fn highlights(buffer: &Buffer, from: usize, to: usize) -> Vec<Rectangle> {
    let to = to.min(text_len(buffer));
    if from >= to {
        return Vec::new();
    }
    let start = cursor_at(buffer, from, Affinity::After);
    let end = cursor_at(buffer, to, Affinity::Before);
    buffer
        .layout_runs()
        .filter_map(|run| {
            let (x, width) = run.highlight(start, end)?;
            (width > 0.0).then(|| {
                Rectangle::new(
                    Point::new(x, run.line_top),
                    Size::new(width, run.line_height),
                )
            })
        })
        .collect()
}

pub(super) fn hit(buffer: &Buffer, size: Size, at: Point) -> usize {
    let x = at.x.clamp(0.0, size.width.max(0.0));
    let y = at.y.clamp(0.0, (size.height - 0.5).max(0.0));
    buffer
        .hit(x, y)
        .map_or(0, |cursor| offset_of(buffer, cursor))
}
