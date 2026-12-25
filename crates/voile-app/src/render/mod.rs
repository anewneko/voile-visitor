mod context;
mod exposure;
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

pub(crate) use context::{Context, options as markdown_options};
pub(crate) use exposure::Exposure;
#[cfg(test)]
pub(crate) use font::bundled as bundled_fonts;
pub(crate) use font::{
    BODY as DEFAULT_FONT, document as document_font, follow_language, heading as heading_font,
    load as load_fonts, mono as mono_font, ui as ui_font, ui_bold as ui_bold_font,
};
pub(crate) use font::{Face, Spacing, Weighting, code_face, prose_accent, prose_face, segments};
#[cfg(test)]
pub(crate) use layout::BlockBounds;
pub(crate) use layout::{Asked, PageLayout};
pub(crate) use marks::MarkTarget;
#[cfg(test)]
pub(crate) use model::Node;
pub(crate) use model::{Highlight, Mark, Privacy, Run};
pub(crate) use page::Page;
pub(crate) use picture::Picture;
#[cfg(test)]
pub(crate) use select::Spot;
pub(crate) use select::{
    DRAG_DISTANCE, Decor, Hit, PieceKey, Selection, cursor_at, decorate, double_click_interval,
    edge_distance, edge_inside, edge_speed, highlights, hit, link_under, selection_lines,
    word_around,
};
pub(crate) use view::style::{
    BLOCK_SPACING, CODE_SIZE, Colors, LINE_HEIGHT, MAX_WIDTH, TEXT_SIZE, heading_size,
};
pub(crate) use view::{
    HEADING_LINE_HEIGHT, heading_frame, page_padding, private_ends, text_span, with_footer,
};
pub(crate) use zoom::Zoom;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    LinkClicked(String),
    LoadImage(String),
    Select(Option<Selection>),
    CopyCode(PieceKey),
    ToggleTask { block: usize, at: usize },
}
