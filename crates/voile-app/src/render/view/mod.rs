mod block;
mod inline;
pub(crate) mod style;

use iced::widget::{column, container, scrollable};
use iced::{Element, Fill, padding};
use voile_core::document::{BlockId, BlockKind};

use super::Message;
use super::page::Page;
use super::select::{self, PieceKey, Selection};
use style::{BLOCK_SPACING, Colors, MAX_WIDTH, TEXT_SIZE};

const HEADING_GAP: f32 = 10.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Look<'a> {
    pub colors: Colors,
    pub links: &'a [String],
    pub size: f32,
    pub depth: usize,
    pub block: usize,
    pub piece: usize,
    pub selection: Option<&'a Selection>,
}

impl Look<'_> {
    pub(crate) fn key(&self) -> PieceKey {
        PieceKey {
            block: self.block,
            piece: self.piece,
        }
    }

    pub(crate) fn selected(&self) -> Option<(usize, usize)> {
        self.selection?.within(self.key())
    }
}

impl Page {
    #[cfg(test)]
    pub(crate) fn view(&self) -> Element<'_, Message> {
        self.view_with(|message| message, |_, _, rendered| rendered)
    }

    pub(crate) fn view_with<'a, M: 'a>(
        &'a self,
        on_message: impl Fn(Message) -> M + Clone + 'a,
        mut slot: impl FnMut(usize, BlockId, Element<'a, M>) -> Element<'a, M>,
    ) -> Element<'a, M> {
        let colors = Colors::from_theme(&self.theme);
        let blocks = self.blocks.iter().zip(&self.block_ids).enumerate().map(
            |(index, (block, container_id))| {
                let look = Look {
                    colors,
                    links: &block.parsed.links,
                    size: TEXT_SIZE,
                    depth: 0,
                    block: index,
                    piece: 0,
                    selection: self.selection.as_ref(),
                };
                let rendered = block::nodes(block.shown(), look).map(on_message.clone());
                let gap = if index > 0 && matches!(block.kind, BlockKind::Heading { .. }) {
                    HEADING_GAP
                } else {
                    0.0
                };
                container(slot(index, block.id, rendered))
                    .id(container_id.clone())
                    .padding(padding::top(gap))
                    .width(Fill)
                    .into()
            },
        );
        let body = column(blocks)
            .spacing(BLOCK_SPACING)
            .padding([32, 40])
            .max_width(MAX_WIDTH);
        let select = move |selection| on_message(Message::Select(selection));
        let body = select::surface(body, self.selection.is_some(), select);
        scrollable(container(body).center_x(Fill))
            .id(self.scroll_id.clone())
            .width(Fill)
            .height(Fill)
            .into()
    }
}
