use iced::advanced::graphics::text::cosmic_text::{Affinity, Buffer, Cursor, LayoutRun};
use iced::{Point, Rectangle, Size};

const EXTENT_SLACK: f32 = 1.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Extent {
    pub min: f32,
    pub max: f32,
}

impl Extent {
    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            min: self.min.max(other.min),
            max: self.max.max(other.max),
        }
    }
}

pub(super) fn extent(buffer: &Buffer) -> Extent {
    let size = buffer.metrics().font_size;
    let mut extent = Extent::default();
    for shape in buffer.lines.iter().filter_map(|line| line.shape_opt()) {
        let mut line = 0.0_f32;
        for word in shape.spans.iter().flat_map(|span| &span.words) {
            let width = word.width(size);
            line += width;
            if !word.blank {
                extent.min = extent.min.max(width);
            }
        }
        extent.max = extent.max.max(line);
    }
    let padded = |width: f32| width.ceil() + EXTENT_SLACK;
    Extent {
        min: padded(extent.min),
        max: padded(extent.max),
    }
}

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

pub(super) fn text(buffer: &Buffer) -> String {
    let lines = buffer.lines.len();
    let mut out = String::new();
    for (index, line) in buffer.lines.iter().enumerate() {
        out.push_str(line.text());
        if index + 1 < lines {
            out.push_str(line.ending().as_str());
        }
    }
    out
}

fn line_starts(buffer: &Buffer) -> Vec<usize> {
    let mut start = 0;
    buffer
        .lines
        .iter()
        .map(|line| {
            let current = start;
            start += line.text().len() + line.ending().as_str().len();
            current
        })
        .collect()
}

pub(crate) fn offset_of(buffer: &Buffer, cursor: Cursor) -> usize {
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

pub(crate) fn cursor_at(buffer: &Buffer, offset: usize, affinity: Affinity) -> Cursor {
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

fn run_span(run: &LayoutRun<'_>, starts: &[usize]) -> (usize, usize) {
    let base = starts.get(run.line_i).copied().unwrap_or(0);
    let start = run.glyphs.iter().map(|glyph| glyph.start).min();
    let end = run.glyphs.iter().map(|glyph| glyph.end).max();
    match (start, end) {
        (Some(start), Some(end)) => (base + start, base + end),
        _ => (base, base),
    }
}

pub(crate) fn highlights(buffer: &Buffer, from: usize, to: usize, width: f32) -> Vec<Rectangle> {
    let total = text_len(buffer);
    let beyond = to > total;
    let to = to.min(total);
    if from > to || (from == to && !beyond) {
        return Vec::new();
    }
    let start = cursor_at(buffer, from, Affinity::After);
    let end = cursor_at(buffer, to, Affinity::Before);
    let starts = line_starts(buffer);
    buffer
        .layout_runs()
        .filter_map(|run| {
            let (run_start, run_end) = run_span(&run, &starts);
            let continues = to > run_end || (beyond && run_end == total);
            let touched = from <= run_end && to >= run_start;
            let text = run.highlight(start, end).filter(|&(_, width)| width > 0.0);
            let (x, text_width) = match text {
                Some(found) => found,
                None if continues && touched => (run.line_w, 0.0),
                None => return None,
            };
            let width = if continues {
                text_width.max(width - x)
            } else {
                text_width
            };
            (width > 0.0).then(|| {
                Rectangle::new(
                    Point::new(x, run.line_top),
                    Size::new(width, run.line_height),
                )
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hit {
    pub offset: usize,
    pub leans_back: bool,
}

pub(crate) fn hit(buffer: &Buffer, size: Size, at: Point) -> Hit {
    let x = at.x.clamp(0.0, size.width.max(0.0));
    let y = at.y.clamp(0.0, (size.height - 0.5).max(0.0));
    buffer.hit(x, y).map_or(
        Hit {
            offset: 0,
            leans_back: false,
        },
        |cursor| Hit {
            offset: offset_of(buffer, cursor),
            leans_back: cursor.affinity == Affinity::Before,
        },
    )
}
