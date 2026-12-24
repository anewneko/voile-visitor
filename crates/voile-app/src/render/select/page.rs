use std::ops::Range;

use super::text::{Chunk, count, plain_text};
use super::{PieceKey, Selection, Spot};
use crate::render::page::Page;
use crate::render::picture::ImageSpec;

impl Page {
    pub(crate) fn set_selection(&mut self, selection: Option<Selection>) {
        self.selection = selection.filter(|selection| selection.anchor != selection.focus);
    }

    pub(crate) fn selection(&self) -> Option<Selection> {
        self.selection
    }

    pub(crate) fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    pub(crate) fn whole_selection(&self) -> Option<Selection> {
        let mut blocks = self.blocks.iter().enumerate();
        let (first, _) = blocks
            .clone()
            .find(|(_, rendered)| count(rendered.shown()) > 0)?;
        let (last, rendered) = blocks.rfind(|(_, rendered)| count(rendered.shown()) > 0)?;
        let chunks = plain_text(rendered.shown());
        let end = chunks.last()?;
        let anchor = Spot {
            key: PieceKey {
                block: first,
                piece: 0,
            },
            offset: 0,
        };
        let focus = Spot {
            key: PieceKey {
                block: last,
                piece: chunks.len() - 1,
            },
            offset: end.text.len(),
        };
        (anchor != focus).then_some(Selection { anchor, focus })
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        self.text_of(self.selection?)
    }

    pub(crate) fn piece_text(&self, key: PieceKey) -> Option<String> {
        self.text_of(Selection {
            anchor: Spot { key, offset: 0 },
            focus: Spot {
                key,
                offset: usize::MAX,
            },
        })
    }

    fn text_of(&self, selection: Selection) -> Option<String> {
        let (start, end) = selection.ordered();
        let mut out = String::new();
        let mut started = false;
        for block in start.key.block..=end.key.block.min(self.blocks.len().saturating_sub(1)) {
            let Some(rendered) = self.blocks.get(block) else {
                break;
            };
            for (piece, chunk) in plain_text(rendered.shown()).into_iter().enumerate() {
                let key = PieceKey { block, piece };
                if key < start.key || key > end.key {
                    continue;
                }
                let from = if key == start.key { start.offset } else { 0 };
                let to = if key == end.key {
                    end.offset
                } else {
                    chunk.text.len()
                };
                let from = floor_boundary(&chunk.text, from);
                let to = floor_boundary(&chunk.text, to).max(from);
                if key == start.key && from == chunk.text.len() && key != end.key {
                    continue;
                }
                if started {
                    out.push(if chunk.same_row { '\t' } else { '\n' });
                }
                started = true;
                copy_range(&mut out, &chunk, from..to, &rendered.parsed.images);
            }
        }
        (!out.is_empty()).then_some(out)
    }
}

fn copy_range(out: &mut String, chunk: &Chunk, range: Range<usize>, specs: &[ImageSpec]) {
    let mut at = range.start;
    for (image, index) in &chunk.images {
        if image.end <= range.start || image.start >= range.end {
            continue;
        }
        out.push_str(&chunk.text[at..image.start.max(at)]);
        if let Some(spec) = specs.get(*index) {
            out.push_str(spec.alt.trim());
        }
        at = image.end.min(range.end).max(at);
    }
    out.push_str(&chunk.text[at..range.end.max(at)]);
}

fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}
