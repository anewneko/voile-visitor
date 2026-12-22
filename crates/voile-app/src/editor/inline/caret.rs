use iced::advanced::graphics::text::cosmic_text::{Affinity, Buffer, LayoutRun};
use iced::{Point, Rectangle, Size};

use super::display::Bias;
use crate::render::{Hit, cursor_at};

pub(crate) fn bias(hit: Hit) -> (usize, Bias) {
    let bias = if hit.leans_back {
        Bias::Before
    } else {
        Bias::After
    };
    (hit.offset, bias)
}

fn run_bounds(run: &LayoutRun<'_>) -> (usize, usize) {
    let start = run
        .glyphs
        .iter()
        .map(|glyph| glyph.start)
        .min()
        .unwrap_or(0);
    let end = run.glyphs.iter().map(|glyph| glyph.end).max().unwrap_or(0);
    (start, end)
}

pub(crate) fn caret(buffer: &Buffer, offset: usize) -> Rectangle {
    let cursor = cursor_at(buffer, offset, Affinity::After);
    let runs: Vec<LayoutRun<'_>> = buffer
        .layout_runs()
        .filter(|run| run.line_i == cursor.line)
        .collect();
    let Some(run) = runs
        .iter()
        .find(|run| cursor.index < run_bounds(run).1)
        .or_else(|| runs.last())
    else {
        let height = buffer.metrics().line_height;
        return Rectangle::new(Point::ORIGIN, Size::new(1.0, height));
    };
    let x = run
        .glyphs
        .iter()
        .find_map(|glyph| {
            if cursor.index <= glyph.start {
                Some(glyph.x)
            } else if cursor.index < glyph.end {
                let share = ratio(cursor.index - glyph.start, glyph.end - glyph.start);
                Some(glyph.x + glyph.w * share)
            } else {
                None
            }
        })
        .unwrap_or(run.line_w);
    Rectangle::new(Point::new(x, run.line_top), Size::new(1.0, run.line_height))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "字元叢集內的位元組數很小，轉成 f32 不會失準"
)]
fn ratio(part: usize, whole: usize) -> f32 {
    part as f32 / whole.max(1) as f32
}

pub(crate) fn line_edges(buffer: &Buffer, offset: usize) -> (usize, usize) {
    let cursor = cursor_at(buffer, offset, Affinity::After);
    let starts = line_starts(buffer);
    let base = starts.get(cursor.line).copied().unwrap_or(0);
    let runs: Vec<(usize, usize)> = buffer
        .layout_runs()
        .filter(|run| run.line_i == cursor.line)
        .map(|run| run_bounds(&run))
        .collect();
    let found = runs
        .iter()
        .find(|(_, end)| cursor.index < *end)
        .or_else(|| runs.last())
        .copied()
        .unwrap_or((0, 0));
    let line_len = buffer
        .lines
        .get(cursor.line)
        .map_or(0, |line| line.text().len());
    let end = if Some(&found) == runs.last() {
        line_len
    } else {
        found.1
    };
    (base + found.0, base + end)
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
