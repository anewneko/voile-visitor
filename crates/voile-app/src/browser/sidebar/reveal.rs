use std::path::Path;

use iced::advanced::widget::operate;
use iced::advanced::widget::operation::{Operation, Outcome, Scrollable};
use iced::widget::Id;
use iced::widget::operation::{AbsoluteOffset, scroll_to};
use iced::{Rectangle, Task, Vector};

use crate::browser::{Browser, Message};
use crate::i18n::Phrase;

pub(super) fn tree_id() -> Id {
    Id::new("sidebar-tree")
}

pub(in crate::browser) fn current_id() -> Id {
    Id::new("sidebar-current-document")
}

pub(in crate::browser) fn goal_id() -> Id {
    Id::new("sidebar-created-folder")
}

impl Browser {
    pub(super) fn reveal_document(&mut self, path: &Path) -> Task<Message> {
        self.sidebar.hidden = false;
        if !self.sidebar.reveal(path) {
            self.status = Some(Phrase::pending(
                "檔案樹裡還沒有這份文件（書庫可能還在掃描，或不收錄這種檔案）",
            ));
            return Task::none();
        }
        show_row(current_id())
    }
}

pub(super) fn show_row(id: Id) -> Task<Message> {
    operate(row_place(id)).then(|row| match row.offset_to_show() {
        Some(y) => scroll_to(
            tree_id(),
            AbsoluteOffset {
                x: None,
                y: Some(y),
            },
        ),
        None => Task::none(),
    })
}

struct FindRow {
    id: Id,
    view: Option<(Rectangle, Rectangle, Vector)>,
    row: Option<Rectangle>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::browser) struct RowPlace {
    pub(in crate::browser) top: f32,
    pub(in crate::browser) height: f32,
    pub(in crate::browser) scrolled: f32,
    pub(in crate::browser) viewport: f32,
}

impl RowPlace {
    pub(in crate::browser) fn is_visible(self) -> bool {
        self.top >= self.scrolled && self.top + self.height <= self.scrolled + self.viewport
    }

    fn offset_to_show(self) -> Option<f32> {
        let centered = self.top - (self.viewport - self.height) / 2.0;
        (!self.is_visible()).then_some(centered.max(0.0))
    }
}

pub(in crate::browser) fn row_place(id: Id) -> impl Operation<RowPlace> {
    FindRow {
        id,
        view: None,
        row: None,
    }
}

impl Operation<RowPlace> for FindRow {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<RowPlace>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.id) {
            self.row = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&tree_id()) {
            self.view = Some((bounds, content, translation));
        }
    }

    fn finish(&self) -> Outcome<RowPlace> {
        match (self.view, self.row) {
            (Some((view, content, translation)), Some(row)) => Outcome::Some(RowPlace {
                top: row.y - content.y,
                height: row.height,
                scrolled: translation.y,
                viewport: view.height,
            }),
            _ => Outcome::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RowPlace;

    #[test]
    fn it_scrolls_only_when_the_row_is_not_fully_visible() {
        let offset = |top: f32| {
            RowPlace {
                top,
                height: 20.0,
                scrolled: 50.0,
                viewport: 200.0,
            }
            .offset_to_show()
        };
        assert_eq!(offset(100.0), None);
        assert_eq!(offset(240.0), Some(150.0));
        assert_eq!(offset(10.0), Some(0.0));
    }
}
