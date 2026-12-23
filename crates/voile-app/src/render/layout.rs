use std::any::Any;
use std::collections::HashMap;

use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Operation, operate};
use iced::widget::Id;
use iced::widget::operation::{self, AbsoluteOffset};
use iced::{Rectangle, Task, Vector};

use super::page::Page;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BlockBounds {
    pub top: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked(pub bool);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageLayout {
    pub scroll_y: f32,
    pub viewport_height: f32,
    pub blocks: Vec<BlockBounds>,
}

impl PageLayout {
    pub(crate) fn top_block(&self) -> Option<(usize, f32)> {
        let index = self
            .blocks
            .partition_point(|block| block.top + block.height <= self.scroll_y)
            .min(self.blocks.len().checked_sub(1)?);
        let block = self.blocks[index];
        Some((index, self.scroll_y - block.top))
    }

    pub(crate) fn shows(&self, index: usize) -> bool {
        self.blocks.get(index).is_some_and(|block| {
            block.top < self.scroll_y + self.viewport_height
                && block.top + block.height > self.scroll_y
        })
    }

    pub(crate) fn offset_of(&self, index: usize, within: f32) -> Option<f32> {
        let block = self.blocks.get(index)?;
        Some((block.top + within.clamp(0.0, block.height)).max(0.0))
    }

    pub(crate) fn reveal(&self, index: usize, from: f32, to: f32) -> Option<f32> {
        const MARGIN: f32 = 24.0;
        let block = self.blocks.get(index)?;
        let top = block.top + block.height * from.clamp(0.0, 1.0);
        let bottom = block.top + block.height * to.clamp(0.0, 1.0);
        let view_bottom = self.scroll_y + self.viewport_height;
        if top < self.scroll_y {
            Some((top - MARGIN).max(0.0))
        } else if bottom > view_bottom {
            Some((bottom + MARGIN - self.viewport_height).max(0.0))
        } else {
            None
        }
    }
}

impl Page {
    pub(crate) fn measure(&self) -> Task<PageLayout> {
        operate(Measure::new(self))
    }

    pub(crate) fn scroll_to_block<M: Send + 'static>(&self, index: usize, within: f32) -> Task<M> {
        let scroll_id = self.scroll_id.clone();
        self.measure()
            .then(move |layout| match layout.offset_of(index, within) {
                Some(y) => operation::scroll_to(
                    scroll_id.clone(),
                    AbsoluteOffset {
                        x: None,
                        y: Some(y),
                    },
                ),
                None => Task::none(),
            })
    }

    pub(crate) fn scroll_within_block<M: Send + 'static>(
        &self,
        index: usize,
        fraction: f32,
    ) -> Task<M> {
        let scroll_id = self.scroll_id.clone();
        self.measure().then(move |layout| {
            let within = layout
                .blocks
                .get(index)
                .map_or(0.0, |block| block.height * fraction);
            match layout.offset_of(index, within) {
                Some(y) => operation::scroll_to(
                    scroll_id.clone(),
                    AbsoluteOffset {
                        x: None,
                        y: Some(y),
                    },
                ),
                None => Task::none(),
            }
        })
    }

    pub(crate) fn reveal_block<M: Send + 'static>(
        &self,
        index: usize,
        from: f32,
        to: f32,
    ) -> Task<M> {
        let scroll_id = self.scroll_id.clone();
        self.measure()
            .then(move |layout| match layout.reveal(index, from, to) {
                Some(y) => operation::scroll_to(
                    scroll_id.clone(),
                    AbsoluteOffset {
                        x: None,
                        y: Some(y),
                    },
                ),
                None => Task::none(),
            })
    }

    pub(crate) fn scroll_by<M: Send + 'static>(&self, dy: f32) -> Task<M> {
        operation::scroll_by(self.scroll_id.clone(), AbsoluteOffset { x: 0.0, y: dy })
    }

    #[cfg(test)]
    pub(crate) fn measure_operation(&self) -> impl Operation<PageLayout> + use<> {
        Measure::new(self)
    }
}

struct Measure {
    scroll_id: Id,
    block_ids: HashMap<Id, usize>,
    viewport: Option<(Rectangle, Rectangle, Vector)>,
    found: Vec<Option<Rectangle>>,
}

impl Measure {
    fn new(page: &Page) -> Self {
        let count = page.len();
        Self {
            scroll_id: page.scroll_id.clone(),
            block_ids: page
                .block_ids
                .iter()
                .take(count)
                .cloned()
                .zip(0..)
                .collect(),
            viewport: None,
            found: vec![None; count],
        }
    }
}

impl Operation<PageLayout> for Measure {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<PageLayout>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(&index) = id.and_then(|id| self.block_ids.get(id)) {
            self.found[index] = Some(bounds);
        }
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(asked) = state.downcast_mut::<Asked>() {
            asked.0 = true;
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.scroll_id) {
            self.viewport = Some((bounds, content_bounds, translation));
        }
    }

    fn finish(&self) -> Outcome<PageLayout> {
        let Some((bounds, content, translation)) = self.viewport else {
            return Outcome::None;
        };
        let blocks: Option<Vec<BlockBounds>> = self
            .found
            .iter()
            .map(|found| {
                found.map(|rect| BlockBounds {
                    top: rect.y - content.y,
                    height: rect.height,
                })
            })
            .collect();
        match blocks {
            Some(blocks) => Outcome::Some(PageLayout {
                scroll_y: translation.y,
                viewport_height: bounds.height,
                blocks,
            }),
            None => Outcome::None,
        }
    }
}
