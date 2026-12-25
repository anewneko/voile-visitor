use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use super::{BatchReport, SkipReason, Skipped};
use crate::document::{BlockKind, Document, SourceRange};
use crate::draft::{ContentHash, save};
use crate::language::{Reason, localized};

const BOM: &str = "\u{feff}";
const CONTEXT: usize = 24;
const EXCERPTS: usize = 3;

/// 取代文字的輸入不能用。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReplaceError {
    /// 沒有輸入要尋找的文字。
    #[error("請輸入要尋找的文字")]
    EmptyFind,
    /// 尋找或取代的文字含有換行。
    #[error("尋找與取代的文字不能含有換行")]
    LineBreak,
}

localized! {
    ReplaceError {
        EmptyFind => { en: "Enter the text to find", ja: "検索するテキストを入力してください" },
        LineBreak => {
            en: "The text to find and its replacement can't contain line breaks",
            ja: "検索と置換のテキストに改行は使えません",
        },
    }
}

/// 一處命中的前後片段（同一行內）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    /// 命中處前面的文字。
    pub before: String,
    /// 命中的文字。
    pub found: String,
    /// 命中處後面的文字。
    pub after: String,
}

/// 一份文件的取代預覽。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacePreview {
    /// 文件路徑。
    pub path: PathBuf,
    /// 預覽時檔案內容的雜湊；寫入前比對，不符就跳過。
    pub base: ContentHash,
    /// 命中幾處（frontmatter 以外）。
    pub count: usize,
    /// 最前面幾處的片段。
    pub excerpts: Vec<Excerpt>,
}

/// 多份文件的取代預覽。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    /// 讀得到的文件，依傳入的順序（含沒有命中的）。
    pub documents: Vec<ReplacePreview>,
    /// 讀不到的文件。
    pub skipped: Vec<Skipped>,
}

/// 原文中 `find` 出現的位置（完全相符、區分大小寫、不重疊，由前往後），不含 frontmatter 與 BOM。
pub fn find_matches(source: &str, find: &str) -> Vec<SourceRange> {
    if find.is_empty() {
        return Vec::new();
    }
    let start = body_start(source);
    source[start..]
        .match_indices(find)
        .map(|(at, found)| SourceRange::new(start + at, start + at + found.len()))
        .collect()
}

/// 把原文中 frontmatter 以外的 `find` 全部換成 `with`，回傳新全文與取代了幾處；沒有命中或結果
/// 不變時為 `None`。其餘文字逐位元組保留（BOM、換行格式不變）。不寫檔。
pub fn replace_text(
    source: &str,
    find: &str,
    with: &str,
) -> Result<Option<(String, usize)>, ReplaceError> {
    check(find, with)?;
    let found = find_matches(source, find);
    if found.is_empty() || find == with {
        return Ok(None);
    }
    let mut text = String::with_capacity(source.len());
    let mut at = 0;
    for range in &found {
        text.push_str(&source[at..range.start]);
        text.push_str(with);
        at = range.end;
    }
    text.push_str(&source[at..]);
    Ok(Some((text, found.len())))
}

/// 讀每份文件，算出命中數與片段，記下內容雜湊（給 [`apply_replace`] 比對）。不寫檔。
pub fn preview_replace(paths: &[PathBuf], find: &str, with: &str) -> Result<Preview, ReplaceError> {
    check(find, with)?;
    let mut preview = Preview::default();
    for path in paths {
        match read(path) {
            Ok((source, base)) => {
                let found = find_matches(&source, find);
                preview.documents.push(ReplacePreview {
                    path: path.clone(),
                    base,
                    count: found.len(),
                    excerpts: found
                        .iter()
                        .take(EXCERPTS)
                        .map(|range| excerpt(&source, *range))
                        .collect(),
                });
            }
            Err(reason) => preview.skipped.push(Skipped {
                path: path.clone(),
                reason,
            }),
        }
    }
    Ok(preview)
}

/// 對每份文件取代文字並寫回。檔案內容和預覽時（`base`）不同就跳過（[`SkipReason::Changed`]）。
pub fn apply_replace(
    targets: &[(PathBuf, ContentHash)],
    find: &str,
    with: &str,
) -> Result<BatchReport, ReplaceError> {
    check(find, with)?;
    let mut report = BatchReport::default();
    for (path, base) in targets {
        let (source, current) = match read(path) {
            Ok(read) => read,
            Err(reason) => {
                report.skip(path.clone(), reason);
                continue;
            }
        };
        if current != *base {
            report.skip(path.clone(), SkipReason::Changed);
            continue;
        }
        let Some((text, count)) = replace_text(&source, find, with)? else {
            report.unchanged.push(path.clone());
            continue;
        };
        match save(path, &text, *base) {
            Ok(_) => {
                report.changed.push(path.clone());
                report.occurrences += count;
            }
            Err(error) => report.skip(path.clone(), error.into()),
        }
    }
    Ok(report)
}

fn check(find: &str, with: &str) -> Result<(), ReplaceError> {
    if find.is_empty() {
        return Err(ReplaceError::EmptyFind);
    }
    if [find, with].iter().any(|text| text.contains(['\r', '\n'])) {
        return Err(ReplaceError::LineBreak);
    }
    Ok(())
}

fn body_start(source: &str) -> usize {
    let document = Document::new(source);
    match document.blocks().first() {
        Some(block) if block.kind() == BlockKind::Frontmatter => block.range().end,
        _ if source.starts_with(BOM) => BOM.len(),
        _ => 0,
    }
}

#[derive(Debug, Error)]
enum ReadFault {
    #[error("無法讀取：{0}")]
    Unreadable(io::Error),
    #[error("不是 UTF-8 文字")]
    NotUtf8,
}

localized! {
    ReadFault {
        Unreadable(source) => {
            en: "The file couldn't be read: {source}",
            ja: "読み取れませんでした：{source}",
        },
        NotUtf8 => { en: "The file isn't UTF-8 text", ja: "UTF-8 のテキストではありません" },
    }
}

fn read(path: &Path) -> Result<(String, ContentHash), SkipReason> {
    let bytes = fs::read(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            SkipReason::Missing
        } else {
            SkipReason::Failed(Reason::new(ReadFault::Unreadable(error)))
        }
    })?;
    let base = ContentHash::of(&bytes);
    let source = String::from_utf8(bytes)
        .map_err(|_| SkipReason::Failed(Reason::new(ReadFault::NotUtf8)))?;
    Ok((source, base))
}

pub(super) fn excerpt(source: &str, range: SourceRange) -> Excerpt {
    let line_start = source[..range.start]
        .rfind(['\n', '\r'])
        .map_or(0, |at| at + 1);
    let line_end = source[range.end..]
        .find(['\n', '\r'])
        .map_or(source.len(), |at| range.end + at);
    let before = &source[line_start..range.start];
    let before_from = before
        .char_indices()
        .rev()
        .nth(CONTEXT - 1)
        .map_or(0, |(at, _)| at);
    let rest = &source[range.end..line_end];
    let after_to = rest
        .char_indices()
        .nth(CONTEXT)
        .map_or(rest.len(), |(at, _)| at);
    let mut before = before[before_from..]
        .trim_start_matches(BOM)
        .trim_start()
        .to_owned();
    if before_from > 0 {
        before.insert(0, '…');
    }
    let mut after = rest[..after_to].trim_end().to_owned();
    if after_to < rest.len() {
        after.push('…');
    }
    Excerpt {
        before,
        found: source[range.start..range.end].to_owned(),
        after,
    }
}
