mod block;
mod copy;
mod grid;
mod inline;
pub(crate) mod style;

use std::collections::HashSet;

use iced::widget::{column, container, scrollable};
use iced::{Element, Fill, padding};
use voile_core::document::{BlockId, BlockKind};

use super::Message;
use super::page::Page;
use super::parse::Parsed;
use super::picture::{Media, Pictures};
use super::select::{self, PieceKey, Selection};
use super::zoom::Zoom;
use style::{BLOCK_SPACING, Colors, MAX_WIDTH, TEXT_SIZE};

pub(crate) use block::{HEADING_LINE_HEIGHT, heading_frame};
pub(crate) use inline::{private_ends, text_span};

const HEADING_GAP: f32 = 10.0;
const PAGE_PADDING: [f32; 2] = [32.0, 40.0];

#[derive(Debug, Clone, Copy)]
pub(crate) struct Look<'a> {
    pub colors: Colors,
    pub parsed: &'a Parsed,
    pub broken: &'a HashSet<String>,
    pub size: f32,
    pub zoom: Zoom,
    pub depth: usize,
    pub block: usize,
    pub piece: usize,
    pub selection: Option<&'a Selection>,
    pub copied: Option<&'a PieceKey>,
    pub pictures: &'a Pictures,
}

impl<'a> Look<'a> {
    pub(crate) fn links(&self) -> &'a [String] {
        &self.parsed.links
    }

    pub(crate) fn media(&self) -> Media<'a> {
        Media {
            specs: &self.parsed.images,
            pictures: self.pictures,
        }
    }

    pub(crate) fn key(&self) -> PieceKey {
        PieceKey {
            block: self.block,
            piece: self.piece,
        }
    }

    pub(crate) fn selected(&self) -> Option<(usize, usize)> {
        self.selection?.within(self.key())
    }

    pub(crate) fn is_broken(&self, link: usize) -> bool {
        self.links()
            .get(link)
            .is_some_and(|dest| self.broken.contains(dest))
    }

    pub(crate) fn px(&self, length: f32) -> f32 {
        self.zoom.scale(length)
    }
}

impl Page {
    #[cfg(test)]
    pub(crate) fn view(&self) -> Element<'_, Message> {
        self.view_at(Zoom::DEFAULT)
    }

    #[cfg(test)]
    pub(crate) fn view_at(&self, zoom: Zoom) -> Element<'_, Message> {
        self.view_with_footer(|message| message, |_, _, rendered| rendered, None, zoom)
    }

    #[cfg(test)]
    pub(crate) fn view_with<'a, M: 'a>(
        &'a self,
        on_message: impl Fn(Message) -> M + Clone + 'a,
        slot: impl FnMut(usize, BlockId, Element<'a, M>) -> Element<'a, M>,
    ) -> Element<'a, M> {
        self.view_with_footer(on_message, slot, None, Zoom::DEFAULT)
    }

    pub(crate) fn view_with_footer<'a, M: 'a>(
        &'a self,
        on_message: impl Fn(Message) -> M + Clone + 'a,
        mut slot: impl FnMut(usize, BlockId, Element<'a, M>) -> Element<'a, M>,
        footer: Option<Element<'a, M>>,
        zoom: Zoom,
    ) -> Element<'a, M> {
        let colors = Colors::from_theme(&self.theme);
        let blocks = self.blocks.iter().zip(&self.block_ids).enumerate().map(
            |(index, (block, container_id))| {
                let look = Look {
                    colors,
                    parsed: &block.parsed,
                    broken: &self.broken,
                    size: zoom.scale(TEXT_SIZE),
                    zoom,
                    depth: 0,
                    block: index,
                    piece: 0,
                    selection: self.selection.as_ref(),
                    copied: self.copied.as_ref(),
                    pictures: &self.pictures,
                };
                let rendered = block::nodes(block.shown(), look).map(on_message.clone());
                let gap = if index > 0 && matches!(block.kind, BlockKind::Heading { .. }) {
                    zoom.scale(HEADING_GAP)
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
            .spacing(zoom.scale(BLOCK_SPACING))
            .padding(page_padding(zoom))
            .max_width(zoom.scale(MAX_WIDTH));
        let select = move |selection| on_message(Message::Select(selection));
        let body = match footer {
            Some(footer) => with_footer(body, footer, zoom),
            None => body.into(),
        };
        let page = scrollable(container(body).center_x(Fill))
            .id(self.scroll_id.clone())
            .width(Fill)
            .height(Fill);
        select::surface(page, self.selection, select).into()
    }
}

pub(crate) fn page_padding(zoom: Zoom) -> [f32; 2] {
    PAGE_PADDING.map(|length| zoom.scale(length))
}

pub(crate) fn with_footer<'a, M: 'a>(
    body: impl Into<Element<'a, M>>,
    footer: Element<'a, M>,
    zoom: Zoom,
) -> Element<'a, M> {
    let [vertical, horizontal] = page_padding(zoom);
    let footer = container(footer).padding(padding::horizontal(horizontal).bottom(vertical));
    column![body.into(), footer]
        .max_width(zoom.scale(MAX_WIDTH))
        .into()
}
