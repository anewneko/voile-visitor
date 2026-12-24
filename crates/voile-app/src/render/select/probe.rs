use std::any::Any;

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::Paragraph as _;
use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::Scrollable;
use iced::widget::Id;
use iced::{Point, Rectangle, Vector};

use super::piece::PieceState;
use super::{PieceKey, Selection, Spot};
use super::{geometry, word};

pub(crate) fn copy_button_id() -> Id {
    Id::new("code-copy")
}

pub(super) struct Found {
    key: PieceKey,
    bounds: Rectangle,
    paragraph: Paragraph,
    links: Vec<Option<usize>>,
}

impl Found {
    fn local(&self, at: Point) -> Point {
        Point::new(at.x - self.bounds.x, at.y - self.bounds.y)
    }

    fn hit(&self, at: Point) -> geometry::Hit {
        geometry::hit(self.paragraph.buffer(), self.bounds.size(), self.local(at))
    }

    pub(super) fn spot(&self, at: Point) -> Spot {
        self.at(self.hit(at).offset)
    }

    fn at(&self, offset: usize) -> Spot {
        Spot {
            key: self.key,
            offset,
        }
    }

    fn start(&self) -> Spot {
        self.at(0)
    }

    fn end(&self) -> Spot {
        self.at(geometry::text_len(self.paragraph.buffer()))
    }

    pub(super) fn word(&self, at: Point) -> Selection {
        let hit = self.hit(at);
        let text = geometry::text(self.paragraph.buffer());
        let range = word::around(&text, hit.offset, hit.leans_back);
        Selection {
            anchor: self.at(range.start),
            focus: self.at(range.end),
        }
    }

    pub(super) fn whole(&self) -> Selection {
        Selection {
            anchor: self.start(),
            focus: self.end(),
        }
    }

    fn selected(&self, selection: Selection) -> Vec<Rectangle> {
        let Some((from, to)) = selection.within(self.key) else {
            return Vec::new();
        };
        let origin = self.bounds.position() - Point::ORIGIN;
        geometry::highlights(self.paragraph.buffer(), from, to, self.bounds.width)
            .into_iter()
            .map(|line| line + origin)
            .collect()
    }

    pub(super) fn link_at(&self, at: Point) -> Option<usize> {
        let span = self.paragraph.hit_span(self.local(at))?;
        self.links.get(span).copied().flatten()
    }

    fn spans_row(&self, y: f32) -> bool {
        y >= self.bounds.y && y < self.bounds.y + self.bounds.height
    }

    fn distance_x(&self, x: f32) -> f32 {
        if x < self.bounds.x {
            self.bounds.x - x
        } else {
            (x - (self.bounds.x + self.bounds.width)).max(0.0)
        }
    }
}

#[derive(Default)]
pub(super) struct Probe {
    found: Vec<Found>,
    shifts: Vec<Vector>,
    pending: Vector,
    buttons: Vec<Rectangle>,
}

impl Probe {
    pub(super) fn into_pieces(mut self) -> Pieces {
        self.found.sort_by_key(|found| found.key);
        Pieces {
            found: self.found,
            buttons: self.buttons,
        }
    }

    pub(super) fn enter(&mut self) {
        let shift = self.shift() + std::mem::replace(&mut self.pending, Vector::ZERO);
        self.shifts.push(shift);
    }

    pub(super) fn leave(&mut self) {
        self.shifts.pop();
    }

    pub(super) fn lines(&self, selection: Selection) -> Vec<Rectangle> {
        let mut found: Vec<&Found> = self.found.iter().collect();
        found.sort_by_key(|found| found.key);
        found
            .into_iter()
            .flat_map(|found| found.selected(selection))
            .collect()
    }

    pub(super) fn link_at(&self, at: Point) -> Option<(usize, usize)> {
        let found = self.found.iter().find(|found| found.bounds.contains(at))?;
        Some((found.key.block, found.link_at(at)?))
    }

    fn shift(&self) -> Vector {
        self.shifts.last().copied().unwrap_or(Vector::ZERO)
    }
}

impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        self.enter();
        operate(self);
        self.leave();
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&copy_button_id()) {
            self.buttons.push(bounds - self.shift());
        }
        self.pending = Vector::ZERO;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.pending = translation;
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(piece) = state.downcast_ref::<PieceState>() {
            self.found.push(Found {
                key: piece.key,
                bounds: bounds - self.shift(),
                paragraph: piece.paragraph.clone(),
                links: piece.links(),
            });
        }
    }
}

pub(super) struct Pieces {
    found: Vec<Found>,
    buttons: Vec<Rectangle>,
}

impl Pieces {
    pub(super) fn on_button(&self, at: Point) -> bool {
        self.buttons.iter().any(|bounds| bounds.contains(at))
    }

    pub(super) fn find(&self, at: Point) -> Option<&Found> {
        self.found.iter().find(|found| found.bounds.contains(at))
    }

    pub(super) fn nearest(&self, at: Point) -> Option<Spot> {
        if let Some(found) = self.find(at) {
            return Some(found.spot(at));
        }
        let beside = self
            .found
            .iter()
            .filter(|found| found.spans_row(at.y))
            .min_by(|a, b| a.distance_x(at.x).total_cmp(&b.distance_x(at.x)));
        if let Some(found) = beside {
            return Some(found.spot(at));
        }
        match self.found.iter().find(|found| found.bounds.y > at.y) {
            Some(below) => Some(below.start()),
            None => self.found.last().map(Found::end),
        }
    }
}
