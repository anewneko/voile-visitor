use std::collections::HashMap;

use iced::Theme;
use iced::widget::Id;
use voile_core::document::{BlockId, BlockKind, Document, SourceRange};

use super::context::Context;
use super::highlight;
use super::model::Node;
use super::parse::{self, Parsed};

pub(crate) struct Page {
    pub(super) blocks: Vec<RenderedBlock>,
    context: Context,
    pub(super) theme: Theme,
    pub(super) scroll_id: Id,
    pub(super) block_ids: Vec<Id>,
}

pub(crate) struct RenderedBlock {
    pub(super) id: BlockId,
    pub(super) kind: BlockKind,
    source: String,
    pub(super) parsed: Parsed,
}

impl Page {
    pub(crate) fn new(document: &Document, theme: &Theme) -> Self {
        let mut page = Self {
            blocks: Vec::new(),
            context: Context::default(),
            theme: theme.clone(),
            scroll_id: Id::unique(),
            block_ids: Vec::new(),
        };
        page.sync(document);
        page
    }

    pub(crate) fn sync(&mut self, document: &Document) {
        let context = Context::from_document(document);
        let mut previous: HashMap<BlockId, RenderedBlock> = if context == self.context {
            self.blocks
                .drain(..)
                .map(|block| (block.id, block))
                .collect()
        } else {
            HashMap::new()
        };
        let dark = self.is_dark();
        self.blocks = document
            .blocks()
            .iter()
            .map(|block| {
                let source = with_leading_indent(document.source(), block.range());
                match previous.remove(&block.id()) {
                    Some(kept) if kept.kind == block.kind() && kept.source == source => kept,
                    _ => RenderedBlock {
                        id: block.id(),
                        kind: block.kind(),
                        source: source.to_owned(),
                        parsed: parse::parse(source, block.kind(), &context, dark),
                    },
                }
            })
            .collect();
        self.context = context;
        while self.block_ids.len() < self.blocks.len() {
            self.block_ids.push(Id::unique());
        }
    }

    pub(crate) fn set_theme(&mut self, theme: &Theme) {
        let was_dark = self.is_dark();
        self.theme = theme.clone();
        let dark = self.is_dark();
        if was_dark != dark {
            for block in &mut self.blocks {
                rehighlight(&mut block.parsed.nodes, dark);
            }
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.blocks.len()
    }

    pub(crate) fn block_id(&self, index: usize) -> Option<BlockId> {
        self.blocks.get(index).map(|block| block.id)
    }

    #[cfg(test)]
    pub(crate) fn container_id(&self, index: usize) -> Option<&Id> {
        self.block_ids
            .get(index)
            .filter(|_| index < self.blocks.len())
    }

    #[cfg(test)]
    pub(crate) fn nodes(&self, index: usize) -> &[Node] {
        self.blocks
            .get(index)
            .map_or(&[], |block| block.parsed.nodes.as_slice())
    }

    #[cfg(test)]
    pub(crate) fn links(&self, index: usize) -> &[String] {
        self.blocks
            .get(index)
            .map_or(&[], |block| block.parsed.links.as_slice())
    }

    fn is_dark(&self) -> bool {
        self.theme.extended_palette().is_dark
    }
}

fn with_leading_indent(source: &str, range: SourceRange) -> &str {
    let before = &source[..range.start];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    let indent = &before[line_start..];
    if indent.bytes().all(|byte| byte == b' ' || byte == b'\t') {
        &source[line_start..range.end]
    } else {
        &source[range.to_range()]
    }
}

fn rehighlight(nodes: &mut [Node], dark: bool) {
    for node in nodes {
        match node {
            Node::Code(code) => highlight::rehighlight(code, dark),
            Node::List { items, .. } => {
                for item in items {
                    rehighlight(&mut item.body, dark);
                }
            }
            Node::Quote(body) | Node::Footnote { body, .. } => rehighlight(body, dark),
            Node::Heading { .. }
            | Node::Paragraph(_)
            | Node::Rule
            | Node::Table(_)
            | Node::Raw(_) => {}
        }
    }
}
