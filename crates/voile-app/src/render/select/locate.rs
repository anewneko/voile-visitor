use std::any::Any;

use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation, operate};
use iced::{Rectangle, Task, Vector};

use super::Selection;
use super::probe::Probe;

pub(crate) fn selection_lines(selection: Selection) -> Task<Vec<Rectangle>> {
    operate(Lines {
        selection,
        probe: Probe::default(),
    })
}

struct Lines {
    selection: Selection,
    probe: Probe,
}

impl Operation<Vec<Rectangle>> for Lines {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Vec<Rectangle>>)) {
        self.probe.enter();
        operate(self);
        self.probe.leave();
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.probe.container(id, bounds);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.probe
            .scrollable(id, bounds, content_bounds, translation, state);
    }

    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        self.probe.custom(id, bounds, state);
    }

    fn finish(&self) -> Outcome<Vec<Rectangle>> {
        Outcome::Some(self.probe.lines(self.selection))
    }
}
