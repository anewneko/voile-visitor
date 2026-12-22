use std::ops::Range;

use similar::{DiffOp, DiffTag};

pub(super) struct Run {
    pub(super) tag: DiffTag,
    pub(super) old: Range<usize>,
    pub(super) new: Range<usize>,
}

pub(super) fn runs(ops: &[DiffOp], old: &[&str], new: &[&str]) -> Vec<Run> {
    let mut runs: Vec<Run> = ops
        .iter()
        .map(|op| {
            let (tag, old, new) = op.as_tag_tuple();
            Run { tag, old, new }
        })
        .collect();
    for index in 1..runs.len().saturating_sub(1) {
        let tokens = match runs[index].tag {
            DiffTag::Insert => new,
            DiffTag::Delete => old,
            DiffTag::Equal | DiffTag::Replace => continue,
        };
        if runs[index - 1].tag == DiffTag::Equal && runs[index + 1].tag == DiffTag::Equal {
            slide(&mut runs, index, tokens);
        }
    }
    runs
}

fn slide(runs: &mut [Run], index: usize, tokens: &[&str]) {
    let range = match runs[index].tag {
        DiffTag::Insert => runs[index].new.clone(),
        _ => runs[index].old.clone(),
    };
    let before = runs[index - 1].old.len();
    let after = runs[index + 1].old.len();
    let mut left = 0;
    while left < before && tokens[range.start - left - 1] == tokens[range.end - left - 1] {
        left += 1;
    }
    let mut right = 0;
    while right < after && tokens[range.start + right] == tokens[range.end + right] {
        right += 1;
    }
    let score = |shift: usize| {
        let start = range.start + shift - left;
        let end = range.end + shift - left;
        let ends = is_break(tokens[end - 1]);
        let starts = start == 0 || is_break(tokens[start - 1]);
        (ends, starts, shift == left)
    };
    let Some(best) = (0..=left + right).max_by_key(|&shift| score(shift)) else {
        return;
    };
    if best == left {
        return;
    }
    let forward = best > left;
    let distance = best.abs_diff(left);
    let shift = |position: &mut usize| {
        if forward {
            *position += distance;
        } else {
            *position -= distance;
        }
    };
    let [previous, moved, next] = &mut runs[index - 1..=index + 1] else {
        return;
    };
    for position in [
        &mut previous.old.end,
        &mut previous.new.end,
        &mut moved.old.start,
        &mut moved.old.end,
        &mut moved.new.start,
        &mut moved.new.end,
        &mut next.old.start,
        &mut next.new.start,
    ] {
        shift(position);
    }
}

fn is_break(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|c| c.is_whitespace() || !c.is_alphanumeric())
}
