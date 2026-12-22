use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};

use super::slide;
use crate::document::SourceRange;

const DEADLINE: Duration = Duration::from_millis(200);
const MAX_TOKENS: usize = 20_000;
const SMALL_GAP: usize = 1;
const MIN_SAME_SHARE: f32 = 0.3;

type Marks = Vec<SourceRange>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Single,
}

pub(super) fn marks(mine: &str, theirs: &str) -> (Marks, Marks) {
    let whole = || (whole(mine), whole(theirs));
    if mine.is_empty() || theirs.is_empty() {
        return whole();
    }
    let old = tokens(mine);
    let new = tokens(theirs);
    if old.len() + new.len() > MAX_TOKENS {
        return whole();
    }
    let old_keys: Vec<&str> = old.iter().map(|range| &mine[range.clone()]).collect();
    let new_keys: Vec<&str> = new.iter().map(|range| &theirs[range.clone()]).collect();
    let deadline = Instant::now() + DEADLINE;
    let ops = capture_diff_slices_deadline(Algorithm::Myers, &old_keys, &new_keys, Some(deadline));
    let runs = slide::runs(&ops, &old_keys, &new_keys);
    let mut old_marks = Vec::new();
    let mut new_marks = Vec::new();
    let mut same_chars = 0;
    let last = runs.len().saturating_sub(1);
    for (index, run) in runs.iter().enumerate() {
        if run.tag == DiffTag::Equal {
            let chars = mine[bytes(&old, &run.old)].chars().count();
            let sandwiched = index > 0 && index < last;
            if !(sandwiched && chars <= SMALL_GAP) {
                same_chars += chars;
                continue;
            }
        }
        push(&mut old_marks, &old, &run.old);
        push(&mut new_marks, &new, &run.new);
    }
    let longest = mine.chars().count().max(theirs.chars().count());
    #[expect(
        clippy::cast_precision_loss,
        reason = "只用來估計相同的比例，字數超過 f32 精度時誤差可忽略"
    )]
    let share = same_chars as f32 / longest as f32;
    if share < MIN_SAME_SHARE {
        return whole();
    }
    (old_marks, new_marks)
}

fn whole(text: &str) -> Marks {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![SourceRange::new(0, text.len())]
    }
}

fn bytes(tokens: &[Range<usize>], range: &Range<usize>) -> Range<usize> {
    match (
        tokens.get(range.start),
        range.end.checked_sub(1).and_then(|last| tokens.get(last)),
    ) {
        (Some(first), Some(last)) if !range.is_empty() => first.start..last.end,
        _ => 0..0,
    }
}

fn push(marks: &mut Marks, tokens: &[Range<usize>], range: &Range<usize>) {
    let span = bytes(tokens, range);
    if span.is_empty() {
        return;
    }
    match marks.last_mut() {
        Some(previous) if previous.end == span.start => previous.end = span.end,
        _ => marks.push(SourceRange::new(span.start, span.end)),
    }
}

fn tokens(text: &str) -> Vec<Range<usize>> {
    let mut tokens = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let kind = class(c);
        let mut end = start + c.len_utf8();
        if kind != Class::Single {
            while let Some(&(next, d)) = chars.peek() {
                if class(d) != kind {
                    break;
                }
                end = next + d.len_utf8();
                chars.next();
            }
        }
        tokens.push(start..end);
    }
    tokens
}

fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if (c.is_alphanumeric() || c == '_') && !is_wide(c) {
        Class::Word
    } else {
        Class::Single
    }
}

fn is_wide(c: char) -> bool {
    matches!(
        u32::from(c),
        0x1100..=0x11FF
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF
            | 0x2_0000..=0x3_FFFF
    )
}
