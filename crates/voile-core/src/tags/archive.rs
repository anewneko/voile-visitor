use std::path::Path;

use yaml_rust2::{Yaml, YamlLoader};

use super::empty::whole_block;
use super::entry::{Line, key_end_for, split_lines, text};
use super::file::read;
use super::{FieldProblem, TagError};
use crate::document::{BlockKind, Document, LineEnding};
use crate::draft::save;
use crate::library::Metadata;

const BOM: &str = "\u{feff}";
const YAML_FENCE: &str = "---";
const KEYS: [&str; 3] = ["archived", "\"archived\"", "'archived'"];

/// 設定 Markdown 原文的歸檔標記，回傳改寫後的全文；已經是要的狀態時回傳 `None`。不寫檔。
///
/// 歸檔：在 frontmatter 加上 `archived: true`（沒有 frontmatter 時在開頭新增一段；原本是
/// `archived: false` 時只換掉值）。取消歸檔：刪掉 `archived:` 那一行；刪掉後 frontmatter 只剩
/// 空白行或空的 `tags`（`tags: []`、`tags:`）時整段刪除，文件回到沒有 frontmatter 的樣子。
/// 其餘文字逐位元組保留，規則與錯誤同標籤的增減（見 [`super::add`]）。
pub fn set_archived(source: &str, archived: bool) -> Result<Option<String>, TagError> {
    if Metadata::parse(source).archived == archived {
        return Ok(None);
    }
    let text = rewrite(source, archived)?;
    if Metadata::parse(&text).archived != archived {
        return unsupported(FieldProblem::Mismatch);
    }
    Ok(Some(text))
}

/// 設定檔案的歸檔標記，有變動時寫回檔案（寫入方式同 [`super::add_to_file`]）。回傳是否有寫入。
pub fn set_archived_in_file(path: &Path, archived: bool) -> Result<bool, TagError> {
    let (source, base) = read(path)?;
    let Some(text) = set_archived(&source, archived)? else {
        return Ok(false);
    };
    save(path, &text, base)?;
    Ok(true)
}

fn rewrite(source: &str, archived: bool) -> Result<String, TagError> {
    let document = Document::new(source);
    let Some(block) = document
        .blocks()
        .first()
        .filter(|block| block.kind() == BlockKind::Frontmatter)
    else {
        let at = if source.starts_with(BOM) {
            BOM.len()
        } else {
            0
        };
        let newline = LineEnding::detect(source).as_str();
        let head = format!("---{newline}archived: true{newline}---{newline}");
        return Ok(splice(source, at, at, &head));
    };
    let range = block.range();
    let lines = split_lines(source, range.start, range.end);
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return unsupported(FieldProblem::Frontmatter);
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
    check_yaml(source, body)?;
    let keys: Vec<(usize, usize)> = body
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let line_text = text(source, line);
            KEYS.iter()
                .find_map(|key| key_end_for(line_text, key))
                .map(|end| (index, line.start + end))
        })
        .collect();
    match keys.as_slice() {
        [] if archived => Ok(splice(
            source,
            last.start,
            last.start,
            &format!("archived: true{newline}"),
        )),
        [] => unsupported(FieldProblem::Unrecognized),
        [(index, value_start)] => {
            if continues(source, &body[index + 1..]) {
                return unsupported(FieldProblem::SeveralLines);
            }
            let line = body[*index];
            if archived {
                Ok(splice(source, *value_start, line.end, " true"))
            } else if let Some((start, end)) = whole_block(source, &lines, Some(*index)) {
                Ok(splice(source, start, end, ""))
            } else {
                Ok(splice(source, line.start, line.next, ""))
            }
        }
        _ => unsupported(FieldProblem::Repeated),
    }
}

fn check_yaml(source: &str, body: &[Line]) -> Result<(), TagError> {
    let yaml = body
        .iter()
        .map(|line| text(source, line))
        .collect::<Vec<_>>()
        .join("\n");
    let documents = YamlLoader::load_from_str(&yaml).map_err(|error| TagError::InvalidYaml {
        reason: error.to_string(),
    })?;
    match documents.first() {
        None | Some(Yaml::Null | Yaml::Hash(_)) => Ok(()),
        Some(_) => Err(TagError::NotAMapping),
    }
}

fn continues(source: &str, rest: &[Line]) -> bool {
    rest.first().is_some_and(|line| {
        let line = text(source, line);
        !line.trim().is_empty() && line.starts_with([' ', '\t'])
    })
}

fn unsupported<T>(reason: FieldProblem) -> Result<T, TagError> {
    Err(TagError::UnsupportedArchived { reason })
}

fn splice(source: &str, start: usize, end: usize, text: &str) -> String {
    let mut result = String::with_capacity(source.len() + text.len());
    result.push_str(&source[..start]);
    result.push_str(text);
    result.push_str(&source[end..]);
    result
}
