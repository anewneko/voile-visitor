use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use iced::Theme;
use iced::widget::Id;
use voile_core::document::{BlockId, BlockKind, Document};

use super::context::Context;
use super::highlight;
use super::marks::{MarkTarget, Marks};
use super::model::Node;
use super::parse::{self, Parsed};
use super::picture::{self, Pictures};
use super::select::{PieceKey, Selection};
use super::view::style::Colors;

static REVISIONS: AtomicU64 = AtomicU64::new(0);

pub(crate) struct Page {
    pub(super) blocks: Vec<RenderedBlock>,
    context: Context,
    pub(super) theme: Theme,
    pub(super) scroll_id: Id,
    pub(super) block_ids: Vec<Id>,
    pub(super) marks: Option<Marks>,
    pub(super) selection: Option<Selection>,
    pub(super) copied: Option<PieceKey>,
    pub(super) broken: HashSet<String>,
    pub(super) pictures: Pictures,
    revision: u64,
}

pub(crate) struct RenderedBlock {
    pub(super) id: BlockId,
    pub(super) kind: BlockKind,
    pub(super) source: String,
    pub(super) parsed: Parsed,
    pub(super) marked: Option<Vec<Node>>,
    pub(super) hits: usize,
}

impl RenderedBlock {
    pub(super) fn shown(&self) -> &[Node] {
        self.marked.as_deref().unwrap_or(&self.parsed.nodes)
    }
}

impl Page {
    pub(crate) fn new(document: &Document, theme: &Theme) -> Self {
        let mut page = Self {
            blocks: Vec::new(),
            context: Context::default(),
            theme: theme.clone(),
            scroll_id: Id::unique(),
            block_ids: Vec::new(),
            marks: None,
            selection: None,
            copied: None,
            broken: HashSet::new(),
            pictures: Pictures::new(),
            revision: 0,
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
                let source = &document.source()[block.range().to_range()];
                match previous.remove(&block.id()) {
                    Some(kept) if kept.kind == block.kind() && kept.source == source => kept,
                    _ => RenderedBlock {
                        id: block.id(),
                        kind: block.kind(),
                        source: source.to_owned(),
                        parsed: parse::parse(source, block.kind(), &context, dark),
                        marked: None,
                        hits: 0,
                    },
                }
            })
            .collect();
        self.context = context;
        self.selection = None;
        self.copied = None;
        self.revision = REVISIONS.fetch_add(1, Ordering::Relaxed) + 1;
        while self.block_ids.len() < self.blocks.len() {
            self.block_ids.push(Id::unique());
        }
        self.apply_marks();
    }

    pub(crate) fn set_marks(&mut self, terms: &[String], current: Option<MarkTarget>) {
        self.marks = (!terms.is_empty()).then(|| Marks {
            terms: terms.to_vec(),
            current,
        });
        self.apply_marks();
    }

    pub(crate) fn clear_marks(&mut self) {
        if self.marks.take().is_some() {
            self.apply_marks();
        }
    }

    pub(crate) fn theme(&self) -> &Theme {
        &self.theme
    }

    pub(crate) fn scroll_id(&self) -> &Id {
        &self.scroll_id
    }

    pub(crate) fn block_ids(&self) -> &[Id] {
        &self.block_ids
    }

    pub(crate) fn set_broken(&mut self, broken: HashSet<String>) {
        self.broken = broken;
    }

    pub(crate) fn has_broken(&self) -> bool {
        !self.broken.is_empty()
    }

    pub(crate) fn broken(&self) -> &HashSet<String> {
        &self.broken
    }

    pub(crate) fn context(&self) -> &Context {
        &self.context
    }

    pub(crate) fn colors(&self) -> Colors {
        Colors::from_theme(&self.theme)
    }

    #[cfg(test)]
    pub(crate) fn has_marks(&self) -> bool {
        self.marks.is_some()
    }

    fn apply_marks(&mut self) {
        for (index, block) in self.blocks.iter_mut().enumerate() {
            block.apply_marks(self.marks.as_ref(), index);
        }
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn set_theme(&mut self, theme: &Theme) {
        let was_dark = self.is_dark();
        self.theme = theme.clone();
        let dark = self.is_dark();
        if was_dark != dark {
            let mut swaps = Vec::new();
            for block in &mut self.blocks {
                if block.parsed.images.is_empty() {
                    rehighlight(&mut block.parsed.nodes, dark);
                    continue;
                }
                let parsed = parse::parse(&block.source, block.kind, &self.context, dark);
                swaps.extend(picture::swaps(&block.parsed.images, &parsed.images));
                block.parsed = parsed;
            }
            self.keep_until_loaded(swaps);
            self.apply_marks();
        }
    }

    #[cfg(test)]
    pub(crate) fn copied(&self) -> Option<PieceKey> {
        self.copied
    }

    pub(crate) fn set_copied(&mut self, copied: Option<PieceKey>) {
        self.copied = copied;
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
    pub(crate) fn shown_nodes(&self, index: usize) -> &[Node] {
        self.blocks.get(index).map_or(&[], RenderedBlock::shown)
    }

    pub(crate) fn links(&self, index: usize) -> &[String] {
        self.blocks
            .get(index)
            .map_or(&[], |block| block.parsed.links.as_slice())
    }

    pub(crate) fn is_dark(&self) -> bool {
        self.theme.extended_palette().is_dark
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
