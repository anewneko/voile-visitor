mod context;
mod font;
mod highlight;
mod layout;
mod marks;
mod model;
mod page;
mod parse;
mod select;
mod view;

#[cfg(test)]
mod tests;

pub(crate) use font::BODY as DEFAULT_FONT;
pub(crate) use layout::PageLayout;
pub(crate) use marks::MarkTarget;
pub(crate) use page::Page;
pub(crate) use select::Selection;
#[cfg(test)]
pub(crate) use select::{PieceKey, Spot};
pub(crate) use view::style::{BLOCK_SPACING, LINE_HEIGHT, MAX_WIDTH, TEXT_SIZE};
pub(crate) use view::with_footer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    LinkClicked(String),
    Select(Option<Selection>),
    ToggleTask { block: usize, at: usize },
}
