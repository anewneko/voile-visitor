use yaml_rust2::{Yaml, YamlLoader};

use super::scalar::{self, FlowList};
use super::{FieldProblem, TagError};
use crate::document::{BlockKind, Document};
use crate::library::list_item_tag;

const BOM: &str = "\u{feff}";
const YAML_FENCE: &str = "---";
const KEYS: [&str; 3] = ["tags", "\"tags\"", "'tags'"];

#[derive(Debug, Clone, Copy)]
pub(super) struct Line {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) next: usize,
}

#[derive(Debug)]
pub(super) enum Located {
    NoFrontmatter { insert_at: usize },
    Frontmatter(Frontmatter),
}

#[derive(Debug)]
pub(super) struct Frontmatter {
    pub(super) closing: usize,
    pub(super) newline: &'static str,
    pub(super) tags: Option<Entry>,
}

#[derive(Debug)]
pub(super) struct Entry {
    pub(super) value_start: usize,
    pub(super) style: Style,
}

#[derive(Debug)]
pub(super) enum Style {
    Empty { end: usize, comment: Option<String> },
    Scalar { end: usize },
    Flow(FlowList),
    Block(BlockList),
}

#[derive(Debug)]
pub(super) struct BlockList {
    pub(super) marker: String,
    pub(super) items: Vec<BlockItem>,
}

#[derive(Debug)]
pub(super) struct BlockItem {
    pub(super) start: usize,
    pub(super) next: usize,
    pub(super) tag: Option<String>,
}

pub(super) fn locate(source: &str) -> Result<Located, TagError> {
    let document = Document::new(source);
    let Some(block) = document
        .blocks()
        .first()
        .filter(|block| block.kind() == BlockKind::Frontmatter)
    else {
        let insert_at = if source.starts_with(BOM) {
            BOM.len()
        } else {
            0
        };
        return Ok(Located::NoFrontmatter { insert_at });
    };
    let range = block.range();
    let lines = split_lines(source, range.start, range.end);
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return Err(TagError::Unsupported {
            reason: FieldProblem::Frontmatter,
        });
    };
    if text(source, first).trim_end() != YAML_FENCE {
        return Err(TagError::Toml);
    }
    let newline = if source[first.end..first.next].starts_with('\r') {
        "\r\n"
    } else {
        "\n"
    };
    let body = &lines[1..lines.len() - 1];
    let value = tags_value(source, body)?;
    let tags = find_entry(source, body, value)?;
    Ok(Located::Frontmatter(Frontmatter {
        closing: last.start,
        newline,
        tags,
    }))
}

pub(super) fn split_lines(source: &str, start: usize, end: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut position = start;
    while position < end {
        let (line_end, next) = match source[position..end].find('\n') {
            Some(index) => (position + index, position + index + 1),
            None => (end, end),
        };
        let content_end = if source[position..line_end].ends_with('\r') {
            line_end - 1
        } else {
            line_end
        };
        lines.push(Line {
            start: position,
            end: content_end,
            next,
        });
        position = next;
    }
    lines
}

pub(super) fn text<'a>(source: &'a str, line: &Line) -> &'a str {
    &source[line.start..line.end]
}

fn tags_value(source: &str, body: &[Line]) -> Result<Option<Yaml>, TagError> {
    let yaml = body
        .iter()
        .map(|line| text(source, line))
        .collect::<Vec<_>>()
        .join("\n");
    let documents = YamlLoader::load_from_str(&yaml).map_err(|error| TagError::InvalidYaml {
        reason: error.to_string(),
    })?;
    match documents.into_iter().next() {
        None | Some(Yaml::Null) => Ok(None),
        Some(Yaml::Hash(map)) => Ok(map.get(&Yaml::String("tags".to_owned())).cloned()),
        Some(_) => Err(TagError::NotAMapping),
    }
}

fn key_end(line: &str) -> Option<usize> {
    KEYS.iter().find_map(|key| key_end_for(line, key))
}

pub(super) fn key_end_for(line: &str, key: &str) -> Option<usize> {
    let rest = line.strip_prefix(key)?;
    let after_space = rest.trim_start_matches([' ', '\t']);
    let after_colon = after_space.strip_prefix(':')?;
    (after_colon.is_empty() || after_colon.starts_with([' ', '\t']))
        .then(|| line.len() - after_colon.len())
}

fn find_entry(source: &str, body: &[Line], value: Option<Yaml>) -> Result<Option<Entry>, TagError> {
    let keys: Vec<(usize, usize)> = body
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            key_end(text(source, line)).map(|end| (index, line.start + end))
        })
        .collect();
    let unsupported = |reason| Err(TagError::Unsupported { reason });
    match (value, keys.as_slice()) {
        (None, []) => Ok(None),
        (Some(value), [(index, value_start)]) => {
            let key = body[*index];
            let rest = following(source, &body[index + 1..]);
            let style = style(source, &key, *value_start, rest, &value)?;
            Ok(Some(Entry {
                value_start: *value_start,
                style,
            }))
        }
        (_, [_, _, ..]) => unsupported(FieldProblem::Repeated),
        _ => unsupported(FieldProblem::Inner),
    }
}

fn following<'a>(source: &str, lines: &'a [Line]) -> &'a [Line] {
    let count = lines
        .iter()
        .take_while(|line| {
            let line = text(source, line);
            line.trim().is_empty() || line.starts_with([' ', '\t']) || is_item(line)
        })
        .count();
    &lines[..count]
}

fn is_item(line: &str) -> bool {
    line.strip_prefix('-')
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
}

fn is_content(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && !trimmed.starts_with('#')
}

fn style(
    source: &str,
    key: &Line,
    value_start: usize,
    rest: &[Line],
    value: &Yaml,
) -> Result<Style, TagError> {
    let unsupported = |reason| Err(TagError::Unsupported { reason });
    let inline = &source[value_start..key.end];
    let trimmed = inline.trim();
    let content: Vec<&Line> = rest
        .iter()
        .filter(|line| is_content(text(source, line)))
        .collect();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return match (value, content.last()) {
            (Yaml::Array(items), Some(_)) => block(source, rest, items).map(Style::Block),
            (Yaml::Null, None) => Ok(Style::Empty {
                end: key.end,
                comment: (!trimmed.is_empty()).then(|| trimmed.to_owned()),
            }),
            (Yaml::String(_), Some(last)) => Ok(Style::Scalar { end: last.end }),
            _ => unsupported(FieldProblem::Unrecognized),
        };
    }
    if trimmed.starts_with(['{', '|', '>', '&', '*', '!']) {
        return unsupported(FieldProblem::NotAList);
    }
    if !content.is_empty() && !matches!(value, Yaml::String(_)) {
        return unsupported(FieldProblem::SeveralLines);
    }
    if trimmed.starts_with('[') {
        let Yaml::Array(items) = value else {
            return unsupported(FieldProblem::Unrecognized);
        };
        let open = value_start + (inline.len() - inline.trim_start().len());
        let list = scalar::split_flow(source, open, key.end, items)?;
        return Ok(Style::Flow(list));
    }
    let end = content.last().map_or(key.end, |last| last.end);
    Ok(Style::Scalar { end })
}

fn block(source: &str, rest: &[Line], values: &[Yaml]) -> Result<BlockList, TagError> {
    let unsupported = |reason| Err(TagError::Unsupported { reason });
    let mut items: Vec<BlockItem> = Vec::new();
    let mut indent: Option<usize> = None;
    let mut marker = String::new();
    for line in rest {
        let line_text = text(source, line);
        if !is_content(line_text) {
            continue;
        }
        let body = line_text.trim_start_matches([' ', '\t']);
        let depth = line_text.len() - body.len();
        match indent {
            Some(item) if depth > item => match items.last_mut() {
                Some(last) => last.next = line.next,
                None => return unsupported(FieldProblem::ListIndent),
            },
            Some(item) if depth < item || !is_item(body) => {
                return unsupported(FieldProblem::ListIndent);
            }
            None if !is_item(body) => return unsupported(FieldProblem::ListIndent),
            _ => {
                if indent.is_none() {
                    indent = Some(depth);
                    marker = item_marker(line_text, depth);
                }
                items.push(BlockItem {
                    start: line.start,
                    next: line.next,
                    tag: None,
                });
            }
        }
    }
    if items.len() != values.len() {
        return unsupported(FieldProblem::ListItem);
    }
    for (item, value) in items.iter_mut().zip(values) {
        item.tag = list_item_tag(value);
    }
    Ok(BlockList { marker, items })
}

fn item_marker(line: &str, depth: usize) -> String {
    let value = line[depth + 1..].trim_start_matches([' ', '\t']);
    if value.is_empty() {
        format!("{}- ", &line[..depth])
    } else {
        line[..line.len() - value.len()].to_owned()
    }
}
