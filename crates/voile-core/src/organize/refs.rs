use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use crate::document::{BlockKind, Document, SourceRange};

#[derive(Default)]
struct Found {
    uses: Vec<(String, usize)>,
    definitions: Vec<(String, Range<usize>)>,
}

/// 範圍 `moved` 中用到、但定義（參考式連結定義或腳註）都在範圍外的標籤，依出現順序、不重複。
pub(crate) fn dangling(document: &Document, moved: SourceRange) -> Vec<String> {
    let found = scan(document);
    let inside = |at: usize| moved.start <= at && at < moved.end;
    let mut labels: Vec<String> = Vec::new();
    for (label, at) in &found.uses {
        if !inside(*at) || labels.contains(label) {
            continue;
        }
        let mut definitions = found
            .definitions
            .iter()
            .filter(|(name, _)| name == label)
            .peekable();
        let defined = definitions.peek().is_some();
        let mut all_outside = definitions.all(|(_, span)| !inside(span.start));
        all_outside &= defined;
        if all_outside {
            labels.push(label.clone());
        }
    }
    labels
}

fn scan(document: &Document) -> Found {
    let source = document.source();
    let start = match document.blocks().first() {
        Some(block) if block.kind() == BlockKind::Frontmatter => block.range().end,
        _ => source.len() - source.trim_start_matches('\u{feff}').len(),
    };
    let text = &source[start..];
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let parser = Parser::new_ext(text, options);
    let mut found = Found {
        definitions: parser
            .reference_definitions()
            .iter()
            .map(|(label, definition)| {
                let span = definition.span.clone();
                (key(label), span.start + start..span.end + start)
            })
            .collect(),
        ..Found::default()
    };
    for (event, range) in parser.into_offset_iter() {
        let at = range.start + start;
        match event {
            Event::Start(Tag::Link { link_type, id, .. } | Tag::Image { link_type, id, .. })
                if matches!(
                    link_type,
                    LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut
                ) =>
            {
                found.uses.push((key(&id), at));
            }
            Event::FootnoteReference(label) => found.uses.push((footnote(&label), at)),
            Event::Start(Tag::FootnoteDefinition(label)) => {
                found
                    .definitions
                    .push((footnote(&label), at..range.end + start));
            }
            _ => {}
        }
    }
    found
}

fn key(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn footnote(label: &str) -> String {
    format!("^{}", key(label))
}
