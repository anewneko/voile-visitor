use std::path::{Path, PathBuf};

use crate::document::{Document, LineEnding, SourceRange};
use crate::draft::ContentHash;
use crate::link::anchors;

pub(crate) struct Source {
    pub(crate) path: PathBuf,
    pub(crate) text: String,
    pub(crate) base: ContentHash,
    pub(crate) document: Document,
}

impl Source {
    pub(crate) fn new(path: PathBuf, text: String, base: ContentHash) -> Self {
        let document = Document::new(text.as_str());
        Self {
            path,
            text,
            base,
            document,
        }
    }

    pub(crate) fn line_ending(&self) -> LineEnding {
        self.document.line_ending()
    }

    pub(crate) fn has_bom(&self) -> bool {
        self.text.starts_with('\u{feff}')
    }

    pub(crate) fn content_start(&self) -> Option<usize> {
        self.document
            .blocks()
            .iter()
            .find(|block| block.kind() != crate::document::BlockKind::Frontmatter)
            .map(|block| block.range().start)
    }

    pub(crate) fn headings_in(&self, range: SourceRange) -> Vec<String> {
        let blocks = self.document.blocks();
        anchors(&self.document)
            .into_iter()
            .filter(|anchor| {
                let start = blocks[anchor.block].range().start;
                range.start <= start && start < range.end
            })
            .map(|anchor| anchor.name)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Origin {
    pub(crate) source: usize,
    pub(crate) range: SourceRange,
}

pub(crate) struct Segment {
    pub(crate) text: String,
    pub(crate) origin: Option<Origin>,
}

pub(crate) struct Assembly {
    pub(crate) path: PathBuf,
    pub(crate) segments: Vec<Segment>,
}

pub(crate) struct Placed {
    pub(crate) range: SourceRange,
    pub(crate) origin: Option<Origin>,
}

impl Assembly {
    pub(crate) fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            segments: Vec::new(),
        }
    }

    pub(crate) fn kept(&mut self, source: usize, text: &str, range: SourceRange) {
        self.push(text[range.to_range()].to_owned(), source, range);
    }

    pub(crate) fn push(&mut self, text: String, source: usize, range: SourceRange) {
        if !text.is_empty() {
            self.segments.push(Segment {
                text,
                origin: Some(Origin { source, range }),
            });
        }
    }

    pub(crate) fn fresh(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !text.is_empty() {
            self.segments.push(Segment { text, origin: None });
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.segments.iter().map(|segment| segment.text.len()).sum()
    }

    pub(crate) fn text(&self) -> String {
        self.segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect()
    }

    pub(crate) fn placed(&self) -> Vec<Placed> {
        let mut start = 0;
        self.segments
            .iter()
            .map(|segment| {
                let range = SourceRange::new(start, start + segment.text.len());
                start = range.end;
                Placed {
                    range,
                    origin: segment.origin,
                }
            })
            .collect()
    }

    pub(crate) fn separate(&mut self, line_ending: LineEnding) {
        let text = self.text();
        let trimmed = text.trim_end_matches([' ', '\t']);
        if trimmed.is_empty() || trimmed == "\u{feff}" {
            return;
        }
        let newlines = trailing_newlines(&text);
        let eol = line_ending.as_str();
        match newlines {
            0 => self.fresh(format!("{eol}{eol}")),
            1 => self.fresh(eol),
            _ => {}
        }
    }

    pub(crate) fn pairs(&self, sources: &[Source]) -> Vec<(usize, String, Option<String>)> {
        let text = self.text();
        let document = Document::new(text.as_str());
        let blocks = document.blocks();
        let found: Vec<(usize, String)> = anchors(&document)
            .into_iter()
            .map(|anchor| (blocks[anchor.block].range().start, anchor.name))
            .collect();
        let mut pairs = Vec::new();
        for placed in self.placed() {
            let Some(origin) = placed.origin else {
                continue;
            };
            let old = sources[origin.source].headings_in(origin.range);
            let mut new = found
                .iter()
                .filter(|(start, _)| placed.range.start <= *start && *start < placed.range.end)
                .map(|(_, name)| name.clone());
            for name in old {
                pairs.push((origin.source, name, new.next()));
            }
        }
        pairs
    }

    pub(crate) fn anchor_at(&self, offset: usize) -> Option<String> {
        let text = self.text();
        let document = Document::new(text.as_str());
        let blocks = document.blocks();
        anchors(&document)
            .into_iter()
            .find(|anchor| blocks[anchor.block].range().start >= offset)
            .map(|anchor| anchor.name)
    }
}

pub(crate) fn trailing_newlines(text: &str) -> usize {
    text.trim_end_matches([' ', '\t', '\r'])
        .bytes()
        .rev()
        .take_while(|byte| matches!(byte, b'\n' | b'\r' | b' ' | b'\t'))
        .filter(|byte| *byte == b'\n')
        .count()
}
