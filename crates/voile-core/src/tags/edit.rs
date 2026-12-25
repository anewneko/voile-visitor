use super::entry::{BlockList, Entry, Located, Style};
use super::scalar::{self, FlowList};
use super::{Change, FieldProblem, TagError};
use crate::document::LineEnding;
use crate::library::same_tag;

const SEPARATOR: &str = ", ";

struct Splice {
    start: usize,
    end: usize,
    text: String,
}

impl Splice {
    fn insert(at: usize, text: String) -> Self {
        Self {
            start: at,
            end: at,
            text,
        }
    }
}

pub(super) fn apply(
    source: &str,
    located: &Located,
    changed: &[String],
    after: &[String],
    change: Change,
) -> Result<String, TagError> {
    let splices = match (located, change) {
        (Located::NoFrontmatter { insert_at }, Change::Add) => {
            let newline = LineEnding::detect(source).as_str();
            vec![Splice::insert(
                *insert_at,
                format!("---{newline}tags: {}{newline}---{newline}", flow(after)),
            )]
        }
        (Located::Frontmatter(frontmatter), _) => match &frontmatter.tags {
            Some(entry) => {
                entry_splices(source, entry, changed, after, change, frontmatter.newline)
            }
            None if change == Change::Add => vec![Splice::insert(
                frontmatter.closing,
                format!("tags: {}{}", flow(after), frontmatter.newline),
            )],
            None => Vec::new(),
        },
        (Located::NoFrontmatter { .. }, Change::Remove) => Vec::new(),
    };
    if splices.is_empty() {
        return Err(TagError::Unsupported {
            reason: FieldProblem::NothingToChange,
        });
    }
    Ok(splice(source, splices))
}

fn entry_splices(
    source: &str,
    entry: &Entry,
    changed: &[String],
    after: &[String],
    change: Change,
    newline: &str,
) -> Vec<Splice> {
    let rewrite = |end: usize, suffix: &str| {
        vec![Splice {
            start: entry.value_start,
            end,
            text: format!(" {}{suffix}", flow(after)),
        }]
    };
    match &entry.style {
        Style::Empty { end, comment } => {
            let comment = comment
                .as_deref()
                .map_or_else(String::new, |comment| format!(" {comment}"));
            rewrite(*end, &comment)
        }
        Style::Scalar { end } => rewrite(*end, ""),
        Style::Flow(list) => flow_splices(source, list, changed, change),
        Style::Block(list) => block_splices(list, changed, change, newline),
    }
}

fn flow_splices(source: &str, list: &FlowList, changed: &[String], change: Change) -> Vec<Splice> {
    let whole = |text: String| {
        vec![Splice {
            start: list.open,
            end: list.close,
            text,
        }]
    };
    let separator = match list.items.as_slice() {
        [first, second, ..] => &source[first.end..second.start],
        _ => SEPARATOR,
    };
    let (Some(first_item), Some(final_item)) = (list.items.first(), list.items.last()) else {
        return whole(flow(changed));
    };
    match change {
        Change::Add => {
            let added: Vec<String> = changed
                .iter()
                .map(|tag| format!("{separator}{}", scalar::format(tag)))
                .collect();
            vec![Splice::insert(final_item.end, added.concat())]
        }
        Change::Remove => {
            let kept: Vec<&str> = list
                .items
                .iter()
                .filter(|item| !is_changed(item.tag.as_ref(), changed))
                .map(|item| &source[item.start..item.end])
                .collect();
            if kept.is_empty() {
                return whole("[]".to_owned());
            }
            vec![Splice {
                start: first_item.start,
                end: final_item.end,
                text: kept.join(separator),
            }]
        }
    }
}

fn block_splices(
    list: &BlockList,
    changed: &[String],
    change: Change,
    newline: &str,
) -> Vec<Splice> {
    match change {
        Change::Add => {
            let Some(final_item) = list.items.last() else {
                return Vec::new();
            };
            let added: Vec<String> = changed
                .iter()
                .map(|tag| format!("{}{}{newline}", list.marker, scalar::format(tag)))
                .collect();
            vec![Splice::insert(final_item.next, added.concat())]
        }
        Change::Remove => list
            .items
            .iter()
            .filter(|item| is_changed(item.tag.as_ref(), changed))
            .map(|item| Splice {
                start: item.start,
                end: item.next,
                text: String::new(),
            })
            .collect(),
    }
}

fn is_changed(tag: Option<&String>, changed: &[String]) -> bool {
    tag.is_some_and(|tag| changed.iter().any(|known| same_tag(known, tag)))
}

fn flow(tags: &[String]) -> String {
    let items: Vec<String> = tags.iter().map(|tag| scalar::format(tag)).collect();
    format!("[{}]", items.join(SEPARATOR))
}

fn splice(source: &str, mut splices: Vec<Splice>) -> String {
    splices.sort_by_key(|splice| splice.start);
    let mut result = String::with_capacity(source.len() + 64);
    let mut position = 0;
    for splice in splices {
        result.push_str(&source[position..splice.start]);
        result.push_str(&splice.text);
        position = splice.end;
    }
    result.push_str(&source[position..]);
    result
}
