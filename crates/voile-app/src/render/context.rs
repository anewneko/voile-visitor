use std::collections::HashMap;

use pulldown_cmark::{Event, Options, Parser, Tag};
use voile_core::document::{BlockKind, Document};

pub(crate) fn options(kind: BlockKind) -> Options {
    let footnotes = if kind == BlockKind::FootnoteDefinition {
        Options::ENABLE_FOOTNOTES
    } else {
        Options::ENABLE_OLD_FOOTNOTES
    };
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | footnotes
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Context {
    references: HashMap<String, String>,
    footnotes: HashMap<String, usize>,
}

impl Context {
    pub(crate) fn from_document(document: &Document) -> Self {
        let source = document.source();
        let parser = Parser::new_ext(source, options(BlockKind::FootnoteDefinition));
        let references = parser
            .reference_definitions()
            .iter()
            .map(|(label, definition)| (normalize(label), definition.dest.to_string()))
            .collect();
        let mut footnotes = HashMap::new();
        let definitions = document
            .blocks()
            .iter()
            .filter(|block| block.kind() == BlockKind::FootnoteDefinition);
        for block in definitions {
            let text = &source[block.range().to_range()];
            if let Some(label) = footnote_label(text) {
                let number = footnotes.len() + 1;
                footnotes.entry(normalize(&label)).or_insert(number);
            }
        }
        Self {
            references,
            footnotes,
        }
    }

    pub(crate) fn reference(&self, label: &str) -> Option<&str> {
        self.references.get(&normalize(label)).map(String::as_str)
    }

    pub(crate) fn footnote(&self, label: &str) -> Option<usize> {
        self.footnotes.get(&normalize(label)).copied()
    }
}

pub(crate) fn footnote_label(text: &str) -> Option<String> {
    Parser::new_ext(text, options(BlockKind::FootnoteDefinition)).find_map(|event| match event {
        Event::Start(Tag::FootnoteDefinition(label)) => Some(label.into_string()),
        _ => None,
    })
}

fn normalize(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
