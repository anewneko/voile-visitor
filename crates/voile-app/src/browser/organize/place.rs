use std::any::Any;

use iced::advanced::widget::operation::{Focusable, Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation, operate};
use iced::{Point, Rectangle, Task, Vector};

use super::area::Area;
use super::{OrganizeMessage, organizing};
use crate::browser::{Browser, Message};
use crate::editor::EDITOR_ID;
use crate::render::selection_lines;

const INSET: f32 = 8.0;
const GAP: f32 = 4.0;

pub(super) fn key_position(area: &Area, lines: &[Rectangle]) -> Point {
    let bounds = area.bounds;
    let visible = |line: &&Rectangle| bounds.contains(line.center());
    let selected = lines
        .iter()
        .rfind(visible)
        .map(|line| Point::new(line.x + line.width, line.y + line.height + GAP));
    let caret = area
        .caret
        .as_ref()
        .filter(visible)
        .map(|caret| Point::new(caret.x, caret.y + caret.height + GAP));
    selected
        .or(caret)
        .unwrap_or_else(|| bounds.position() + Vector::new(INSET, INSET))
}

impl Browser {
    pub(super) fn context_key(&self) -> Task<Message> {
        let Some(loaded) = self.active_tab().and_then(|tab| tab.content.loaded()) else {
            return Task::none();
        };
        if self.is_asking() {
            return Task::none();
        }
        let selection = loaded.page.selection();
        operate(FocusedArea(None)).then(move |area| {
            let lines = selection.map_or_else(|| Task::done(Vec::new()), selection_lines);
            lines.map(move |lines| {
                let at = key_position(&area, &lines);
                organizing(OrganizeMessage::Context {
                    at,
                    y: at.y - area.bounds.y,
                    by_key: true,
                })
            })
        })
    }
}

pub(super) fn editor_covers(at: Point) -> Task<bool> {
    operate(EditorCovers {
        at,
        scrolled: Vector::ZERO,
        entering: Vector::ZERO,
        covered: false,
    })
}

struct EditorCovers {
    at: Point,
    scrolled: Vector,
    entering: Vector,
    covered: bool,
}

impl Operation<bool> for EditorCovers {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<bool>)) {
        let outside = self.scrolled;
        self.scrolled = outside + std::mem::replace(&mut self.entering, Vector::ZERO);
        operate(self);
        self.scrolled = outside;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.entering = translation;
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        if id == Some(&Id::new(EDITOR_ID)) {
            self.covered = bounds.contains(self.at + self.scrolled);
        }
    }

    fn finish(&self) -> Outcome<bool> {
        Outcome::Some(self.covered)
    }
}

struct FocusedArea(Option<Area>);

impl Operation<Area> for FocusedArea {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Area>)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(area) = state.downcast_ref::<Area>().filter(|area| area.focused) {
            self.0 = Some(*area);
        }
    }

    fn finish(&self) -> Outcome<Area> {
        self.0.map_or(Outcome::None, Outcome::Some)
    }
}
