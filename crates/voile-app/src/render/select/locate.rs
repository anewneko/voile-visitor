use std::any::Any;

use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation, operate};
use iced::{Point, Rectangle, Task, Vector};

use super::Selection;
use super::probe::Probe;

pub(crate) fn selection_lines(selection: Selection) -> Task<Vec<Rectangle>> {
    operate(Locate {
        probe: Probe::default(),
        find: move |probe: &Probe| probe.lines(selection),
    })
}

pub(crate) fn link_under(at: Point) -> Task<Option<(usize, usize)>> {
    operate(Locate {
        probe: Probe::default(),
        find: move |probe: &Probe| probe.link_at(at),
    })
}

struct Locate<F> {
    probe: Probe,
    find: F,
}

impl<T, F: Fn(&Probe) -> T + Send> Operation<T> for Locate<F> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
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

    fn finish(&self) -> Outcome<T> {
        Outcome::Some((self.find)(&self.probe))
    }
}
