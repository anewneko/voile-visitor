mod context;
mod font;
mod highlight;
mod layout;
mod marks;
mod model;
mod page;
mod parse;
mod picture;
mod select;
mod view;
mod zoom;

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use font::bundled as bundled_fonts;
pub(crate) use font::{
    BODY as DEFAULT_FONT, heading as heading_font, load as load_fonts, mono as mono_font,
    ui as ui_font, ui_bold as ui_bold_font,
};
#[cfg(test)]
pub(crate) use layout::BlockBounds;
pub(crate) use layout::PageLayout;
pub(crate) use marks::MarkTarget;
pub(crate) use page::Page;
pub(crate) use picture::Picture;
pub(crate) use select::Selection;
#[cfg(test)]
pub(crate) use select::{PieceKey, Spot};
pub(crate) use view::style::{BLOCK_SPACING, Colors, LINE_HEIGHT, MAX_WIDTH, TEXT_SIZE};
pub(crate) use view::{page_padding, with_footer};
pub(crate) use zoom::Zoom;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    LinkClicked(String),
    LoadImage(String),
    Select(Option<Selection>),
    ToggleTask { block: usize, at: usize },
}
