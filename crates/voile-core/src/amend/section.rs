use super::AmendError;
use super::text::unix;
use crate::document::{BlockKind, Document, SourceRange};
use crate::link::anchors;
use crate::organize::section;
use crate::privacy::Masked;

const LISTED_HEADINGS: usize = 50;

struct Heading {
    block: usize,
    level: u8,
    text: String,
    anchor: String,
}

/// 在 `wanted` 這一節（到下一個同層或更高層的標題之前，含子章節）的結尾加入 `text`，回傳修改後的全文。
///
/// `wanted` 是標題的文字（可以帶 `#` 記號，這時層級也要相同），或以 `#` 開頭的錨點。
/// 加入的內容前後各保證一個空行，換行沿用原檔的主要格式，檔尾有無換行不變。
pub fn append_to_section(source: &str, wanted: &str, text: &str) -> Result<String, AmendError> {
    let text = unix(text);
    let text = trim_blank_lines(&text);
    if text.is_empty() {
        return Err(AmendError::NoText);
    }
    let masked = Masked::new(source);
    let document = Document::new(masked.text());
    let heading = find(&document, wanted)?;
    let blocks = document.blocks();
    let end = section(&document, heading).end;
    let at = blocks[end - 1].range().end;
    let eol = document.line_ending().as_str();
    let after = match newlines_at(&masked.text()[at..]) {
        _ if end == blocks.len() => "",
        0 | 1 => eol,
        _ => "",
    };
    let before = [eol, eol].concat();
    let added = document.line_ending().normalize(text);
    let added = [before.as_str(), &added, after].concat();
    let changed = masked.replace(SourceRange::new(at, at), &added)?;
    if merges(&document, end, &changed, at + before.len()) {
        return Err(AmendError::Merges);
    }
    Ok(changed)
}

fn find(document: &Document, wanted: &str) -> Result<usize, AmendError> {
    let headings = headings(document);
    let wanted = wanted.trim();
    let marks = wanted.len() - wanted.trim_start_matches('#').len();
    let rest = &wanted[marks..];
    let is_anchor = marks == 1 && !rest.starts_with(char::is_whitespace);
    let found: Vec<&Heading> = headings
        .iter()
        .filter(|heading| {
            if is_anchor {
                heading.anchor == rest
            } else {
                (marks == 0 || usize::from(heading.level) == marks)
                    && heading.text.trim() == rest.trim()
            }
        })
        .collect();
    match found.as_slice() {
        [heading] => Ok(heading.block),
        [] => Err(AmendError::NoSection {
            wanted: wanted.to_owned(),
            headings: headings
                .iter()
                .take(LISTED_HEADINGS)
                .map(|heading| format!("{}（#{}）", heading.text.trim(), heading.anchor))
                .collect(),
        }),
        _ => Err(AmendError::ManySections {
            wanted: wanted.to_owned(),
            anchors: found
                .iter()
                .map(|heading| format!("#{}", heading.anchor))
                .collect(),
        }),
    }
}

fn headings(document: &Document) -> Vec<Heading> {
    anchors(document)
        .into_iter()
        .filter_map(|anchor| {
            let block = document.blocks().get(anchor.block)?;
            let BlockKind::Heading { level } = block.kind() else {
                return None;
            };
            Some(Heading {
                block: anchor.block,
                level,
                text: block.heading_text().unwrap_or_default().to_owned(),
                anchor: anchor.name,
            })
        })
        .collect()
}

fn merges(before: &Document, end: usize, changed: &str, start: usize) -> bool {
    let masked = Masked::new(changed);
    let after = Document::new(masked.text());
    let kept = |index: usize, other: usize, shift: usize| {
        let (Some(old), Some(new)) = (before.blocks().get(index), after.blocks().get(other)) else {
            return false;
        };
        old.kind() == new.kind()
            && old.range().start + shift == new.range().start
            && old.range().end + shift == new.range().end
    };
    let following = before.blocks().len() - end;
    let Some(first_following) = after.blocks().len().checked_sub(following) else {
        return true;
    };
    let grown = masked.text().len() - before.source().len();
    let last_grew = matches!(before.blocks()[end - 1].kind(), BlockKind::List { .. })
        && after.blocks().get(end - 1).is_some_and(|block| {
            block.kind() == before.blocks()[end - 1].kind()
                && block.range().start == before.blocks()[end - 1].range().start
        });
    let separate = after
        .blocks()
        .iter()
        .any(|block| block.range().start == start);
    let preceding = (0..end - 1).all(|index| kept(index, index, 0))
        && (last_grew || (separate && kept(end - 1, end - 1, 0)));
    let trailing = (0..following).all(|index| kept(end + index, first_following + index, grown));
    !(preceding && trailing)
}

fn trim_blank_lines(text: &str) -> &str {
    let text = text.trim_end();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if !line.trim().is_empty() {
            break;
        }
        start += line.len();
    }
    &text[start..]
}

fn newlines_at(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        .filter(|byte| *byte == b'\n')
        .count()
}
