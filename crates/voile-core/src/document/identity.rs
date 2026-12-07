use std::collections::{HashMap, VecDeque};
use std::ops::Range;

use super::block::{Block, BlockId, BlockKind};
use super::parse::ParsedBlock;

pub(super) struct Previous<'a> {
    pub(super) source: &'a str,
    pub(super) blocks: &'a [Block],
}

pub(super) fn assign_ids(
    previous: &Previous<'_>,
    source: &str,
    parsed: Vec<ParsedBlock>,
    next_id: &mut u64,
) -> Vec<Block> {
    let matcher = Matcher {
        previous,
        source,
        parsed: &parsed,
    };
    let ids = matcher.inherited_ids();
    parsed
        .into_iter()
        .zip(ids)
        .map(|(block, inherited)| Block {
            id: inherited.unwrap_or_else(|| fresh_id(next_id)),
            kind: block.kind,
            range: block.range,
            heading_text: block.heading_text,
        })
        .collect()
}

fn fresh_id(next_id: &mut u64) -> BlockId {
    let id = BlockId(*next_id);
    *next_id += 1;
    id
}

struct Matcher<'a> {
    previous: &'a Previous<'a>,
    source: &'a str,
    parsed: &'a [ParsedBlock],
}

impl Matcher<'_> {
    fn old_text(&self, index: usize) -> &str {
        &self.previous.source[self.previous.blocks[index].range.to_range()]
    }

    fn new_text(&self, index: usize) -> &str {
        &self.source[self.parsed[index].range.to_range()]
    }

    fn same_content(&self, old: usize, new: usize) -> bool {
        self.previous.blocks[old].kind == self.parsed[new].kind
            && self.old_text(old) == self.new_text(new)
    }

    fn inherited_ids(&self) -> Vec<Option<BlockId>> {
        let old_len = self.previous.blocks.len();
        let new_len = self.parsed.len();
        let mut ids = vec![None; new_len];

        let mut prefix = 0;
        while prefix < old_len.min(new_len)
            && self.previous.blocks[prefix].range.start == self.parsed[prefix].range.start
            && self.same_content(prefix, prefix)
        {
            ids[prefix] = Some(self.previous.blocks[prefix].id);
            prefix += 1;
        }

        let mut suffix = 0;
        while suffix < (old_len - prefix).min(new_len - prefix) {
            let old = old_len - 1 - suffix;
            let new = new_len - 1 - suffix;
            let old_tail = self.previous.source.len() - self.previous.blocks[old].range.start;
            let new_tail = self.source.len() - self.parsed[new].range.start;
            if old_tail != new_tail || !self.same_content(old, new) {
                break;
            }
            ids[new] = Some(self.previous.blocks[old].id);
            suffix += 1;
        }

        self.match_middle(prefix..old_len - suffix, prefix..new_len - suffix, &mut ids);
        ids
    }

    fn match_middle(&self, old: Range<usize>, new: Range<usize>, ids: &mut [Option<BlockId>]) {
        let mut candidates: HashMap<(&str, BlockKind), VecDeque<usize>> = HashMap::new();
        for index in old.clone() {
            let key = (self.old_text(index), self.previous.blocks[index].kind);
            candidates.entry(key).or_default().push_back(index);
        }

        let mut pairs = Vec::new();
        let mut next_old = old.start;
        for index in new.clone() {
            let key = (self.new_text(index), self.parsed[index].kind);
            let Some(queue) = candidates.get_mut(&key) else {
                continue;
            };
            while queue.front().is_some_and(|candidate| *candidate < next_old) {
                queue.pop_front();
            }
            if let Some(matched) = queue.pop_front() {
                ids[index] = Some(self.previous.blocks[matched].id);
                pairs.push((matched, index));
                next_old = matched + 1;
            }
        }

        let mut gap_old = old.start;
        let mut gap_new = new.start;
        pairs.push((old.end, new.end));
        for (matched_old, matched_new) in pairs {
            if gap_old < matched_old && gap_new < matched_new {
                ids[gap_new] = Some(self.previous.blocks[gap_old].id);
            }
            gap_old = matched_old + 1;
            gap_new = matched_new + 1;
        }
    }
}
