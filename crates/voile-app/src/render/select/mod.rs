mod click;
mod decorate;
mod figure;
mod geometry;
mod gesture;
mod locate;
mod page;
mod piece;
mod pointer;
mod probe;
mod scroll;
mod source;
mod surface;
mod text;
mod word;

#[cfg(test)]
mod tests;

pub(crate) use click::double_click_interval;
pub(crate) use decorate::{Decor, decorate};
pub(crate) use figure::{Figure, FigureStyle, initial_span};
pub(crate) use geometry::{Extent, Hit, cursor_at, highlights, hit};
pub(crate) use gesture::DRAG_DISTANCE;
pub(crate) use locate::{link_under, selection_lines};
pub(crate) use piece::{Piece, piece};
pub(crate) use probe::copy_button_id;
pub(crate) use scroll::{distance as edge_distance, inside as edge_inside, speed as edge_speed};
pub(crate) use surface::surface;
pub(crate) use text::count;
pub(crate) use word::around as word_around;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PieceKey {
    pub block: usize,
    pub piece: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot {
    pub key: PieceKey,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Selection {
    pub anchor: Spot,
    pub focus: Spot,
}

impl Selection {
    pub(crate) fn ordered(self) -> (Spot, Spot) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    pub(crate) fn within(self, key: PieceKey) -> Option<(usize, usize)> {
        let (start, end) = self.ordered();
        if start == end || key < start.key || key > end.key {
            return None;
        }
        let from = if key == start.key { start.offset } else { 0 };
        let to = if key == end.key {
            end.offset
        } else {
            usize::MAX
        };
        Some((from, to))
    }
}
