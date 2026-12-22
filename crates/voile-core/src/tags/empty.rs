use super::entry::{Line, key_end_for, split_lines, text};
use crate::document::{BlockKind, Document};

const YAML_FENCE: &str = "---";
const TAG_KEYS: [&str; 3] = ["tags", "\"tags\"", "'tags'"];
const EMPTY_VALUES: [&str; 2] = ["", "[]"];

pub(super) fn frontmatter_lines(source: &str) -> Option<Vec<Line>> {
    let document = Document::new(source);
    let block = document
        .blocks()
        .first()
        .filter(|block| block.kind() == BlockKind::Frontmatter)?;
    let range = block.range();
    let lines = split_lines(source, range.start, range.end);
    let first = lines.first()?;
    (lines.len() >= 2 && text(source, first).trim_end() == YAML_FENCE).then_some(lines)
}

pub(super) fn whole_block(
    source: &str,
    lines: &[Line],
    skip: Option<usize>,
) -> Option<(usize, usize)> {
    let (first, last) = (lines.first()?, lines.last()?);
    let body = lines.get(1..lines.len() - 1)?;
    let mut content = body
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != skip)
        .map(|(_, line)| text(source, line))
        .filter(|line| !line.trim().is_empty());
    let empty = match (content.next(), content.next()) {
        (None, _) => true,
        (Some(only), None) => is_empty_tags(only),
        _ => false,
    };
    if !empty {
        return None;
    }
    let mut end = last.next;
    if last.next == last.end {
        let rest = &source[end..];
        end += if rest.starts_with("\r\n") {
            2
        } else {
            usize::from(rest.starts_with('\n'))
        };
    }
    Some((first.start, end))
}

pub(super) fn drop_empty(source: String) -> String {
    let Some((start, end)) =
        frontmatter_lines(&source).and_then(|lines| whole_block(&source, &lines, None))
    else {
        return source;
    };
    let mut result = String::with_capacity(source.len());
    result.push_str(&source[..start]);
    result.push_str(&source[end..]);
    result
}

fn is_empty_tags(line: &str) -> bool {
    TAG_KEYS
        .iter()
        .find_map(|key| key_end_for(line, key))
        .is_some_and(|end| EMPTY_VALUES.contains(&line[end..].trim()))
}
