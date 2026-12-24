use yaml_rust2::{Yaml, YamlLoader};

use super::{FieldProblem, TagError};
use crate::library::list_item_tag;

#[derive(Debug)]
pub(super) struct FlowList {
    pub(super) open: usize,
    pub(super) close: usize,
    pub(super) items: Vec<FlowItem>,
}

#[derive(Debug)]
pub(super) struct FlowItem {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) tag: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    None,
    Single,
    Double,
}

pub(super) fn split_flow(
    source: &str,
    open: usize,
    line_end: usize,
    values: &[Yaml],
) -> Result<FlowList, TagError> {
    let unsupported = |reason| TagError::Unsupported { reason };
    let line = &source[open..line_end];
    let mut quote = Quote::None;
    let mut escaped = false;
    let mut item_start: Option<usize> = None;
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut last_content = 0;
    let mut close = None;
    for (index, character) in line.char_indices().skip(1) {
        let after = index + character.len_utf8();
        match quote {
            Quote::Double | Quote::Single if escaped => escaped = false,
            Quote::Double if character == '\\' => escaped = true,
            Quote::Double if character == '"' => quote = Quote::None,
            Quote::Single if character == '\'' => {
                if line[after..].starts_with('\'') {
                    escaped = true;
                } else {
                    quote = Quote::None;
                }
            }
            Quote::Double | Quote::Single => {}
            Quote::None => match character {
                ',' | ']' => {
                    if let Some(start) = item_start.take() {
                        spans.push((start, last_content));
                    }
                    if character == ']' {
                        close = Some(after);
                        break;
                    }
                    continue;
                }
                '[' | '{' => return Err(unsupported(FieldProblem::NestedList)),
                ' ' | '\t' => continue,
                '#' if line[..index].ends_with([' ', '\t']) => break,
                '"' | '\'' if item_start.is_none() => {
                    quote = if character == '"' {
                        Quote::Double
                    } else {
                        Quote::Single
                    };
                }
                _ => {}
            },
        }
        item_start.get_or_insert(index);
        last_content = after;
    }
    let close = close.ok_or_else(|| unsupported(FieldProblem::InlineListLines))?;
    if spans.len() != values.len() {
        return Err(unsupported(FieldProblem::ListItem));
    }
    let items = spans
        .into_iter()
        .zip(values)
        .map(|((start, end), value)| FlowItem {
            start: open + start,
            end: open + end,
            tag: list_item_tag(value),
        })
        .collect();
    Ok(FlowList {
        open,
        close: open + close,
        items,
    })
}

pub(super) fn format(tag: &str) -> String {
    if is_plain(tag) {
        return tag.to_owned();
    }
    let escaped = tag.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn is_plain(tag: &str) -> bool {
    let expected = Yaml::String(tag.to_owned());
    [format!("[{tag}]"), format!("- {tag}")]
        .iter()
        .all(|wrapped| match YamlLoader::load_from_str(wrapped) {
            Ok(documents) => documents.first() == Some(&Yaml::Array(vec![expected.clone()])),
            Err(_) => false,
        })
}
