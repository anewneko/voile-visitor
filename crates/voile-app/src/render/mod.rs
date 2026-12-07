mod context;
mod font;
mod highlight;
mod layout;
mod model;
mod page;
mod parse;
pub(crate) mod showcase;
mod view;

#[cfg(test)]
mod tests;

pub(crate) use font::BODY as DEFAULT_FONT;
pub(crate) use layout::PageLayout;
pub(crate) use page::Page;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    LinkClicked(String),
}
