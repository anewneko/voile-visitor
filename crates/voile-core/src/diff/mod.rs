//! 兩個版本的差異比對與逐段合併：存檔衝突時比對「我的版本」和「檔案目前的版本」。
//!
//! 以行比對，連續不同的行合成一段差異（[`Hunk`]），使用者逐段選擇採用哪一邊。
//! 段內再以字比對、標出不同的地方：中文一個字一個字比，英文與數字以單字為單位。
//! 比較時不看換行格式（`\n` 與 `\r\n` 視為相同），合併結果的換行格式跟我的版本一致。

mod inline;
mod lines;
mod merge;
mod slide;

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};

use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use thiserror::Error;

use crate::document::{LineEnding, SourceRange};
use crate::language::localized;
use lines::Line;

pub use merge::Merge;

const LINE_DEADLINE: Duration = Duration::from_secs(1);

/// 合併時採用哪一邊。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// 我的版本（分頁裡未存的內容）。
    Mine,
    /// 檔案目前的版本。
    Theirs,
}

/// 比對結果的一個片段：兩邊相同的行，或一段差異。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// 兩邊相同的連續行。
    Same(Same),
    /// 一段差異。
    Changed(Hunk),
}

/// 兩邊相同的連續行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Same {
    /// 顯示用文字：各行以 `\n` 連接，不含最後的換行。
    pub text: String,
    /// 行數。
    pub lines: usize,
    source: SourceRange,
}

/// 一段差異：兩邊各自連續的若干行，其中一邊可以沒有內容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// 我的版本這一段。
    pub mine: Version,
    /// 檔案版本這一段。
    pub theirs: Version,
}

/// 一段差異中某一邊的內容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// 顯示用文字：各行以 `\n` 連接，不含最後的換行。這一邊沒有這段時是空字串。
    pub text: String,
    /// 行數；0 表示這一邊沒有這段。
    pub lines: usize,
    /// `text` 中和另一邊不同的部分：位元組範圍，落在字元邊界上，依序排列且不重疊。
    pub marks: Vec<SourceRange>,
    source: SourceRange,
}

/// 兩個版本的比對結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    mine: String,
    theirs: String,
    segments: Vec<Segment>,
}

/// 讀取檔案版本失敗。
#[derive(Debug, Error)]
pub enum DiffError {
    /// 讀不到檔案（不存在、被鎖住等）。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 檔案內容不是 UTF-8 文字。
    #[error("{} 的內容不是 UTF-8 文字", path.display())]
    InvalidUtf8 {
        /// 檔案路徑。
        path: PathBuf,
    },
}

localized! {
    DiffError {
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        InvalidUtf8 { path } => {
            en: "The content of {path} isn't UTF-8 text",
            ja: "{path} の内容は UTF-8 のテキストではありません",
        },
    }
}

impl Diff {
    /// 比對我的版本 `mine` 與檔案版本 `theirs`。
    pub fn new(mine: impl Into<String>, theirs: impl Into<String>) -> Self {
        let mine = mine.into();
        let theirs = theirs.into();
        let segments = segments(&mine, &theirs);
        Self {
            mine,
            theirs,
            segments,
        }
    }

    /// 讀取 `path` 目前的內容當作檔案版本，和 `mine` 比對。
    pub fn against_file(mine: impl Into<String>, path: &Path) -> Result<Self, DiffError> {
        let bytes = fs::read(path).map_err(|source| DiffError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let theirs = String::from_utf8(bytes).map_err(|_| DiffError::InvalidUtf8 {
            path: path.to_path_buf(),
        })?;
        Ok(Self::new(mine, theirs))
    }

    /// 我的版本的原文。
    pub fn mine(&self) -> &str {
        &self.mine
    }

    /// 檔案版本的原文。
    pub fn theirs(&self) -> &str {
        &self.theirs
    }

    /// 依原文順序排列的片段。
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// 依序列出各段差異。
    pub fn hunks(&self) -> impl Iterator<Item = &Hunk> {
        self.segments.iter().filter_map(|segment| match segment {
            Segment::Changed(hunk) => Some(hunk),
            Segment::Same(_) => None,
        })
    }

    /// 差異的段數。
    pub fn hunk_count(&self) -> usize {
        self.hunks().count()
    }

    /// 依 `choices`（每段差異依序一個）組出合併結果；個數和段數不符時為 `None`。
    ///
    /// 相同的行與採用我的版本的段，原文逐位元組保留；採用檔案版本的段，換行改成我的版本的格式。
    pub fn merged(&self, choices: &[Side]) -> Option<String> {
        let ending = LineEnding::detect(&self.mine);
        let mut result = String::with_capacity(self.mine.len().max(self.theirs.len()));
        let mut choices = choices.iter();
        for segment in &self.segments {
            let lines = match segment {
                Segment::Same(same) => Cow::Borrowed(&self.mine[same.source.to_range()]),
                Segment::Changed(hunk) => match choices.next()? {
                    Side::Mine => Cow::Borrowed(&self.mine[hunk.mine.source.to_range()]),
                    Side::Theirs => ending.normalize(&self.theirs[hunk.theirs.source.to_range()]),
                },
            };
            append(&mut result, &lines, ending);
        }
        choices.next().is_none().then_some(result)
    }
}

fn append(result: &mut String, lines: &str, ending: LineEnding) {
    if lines.is_empty() {
        return;
    }
    if !result.is_empty() && !result.ends_with('\n') {
        result.push_str(ending.as_str());
    }
    result.push_str(lines);
}

fn segments(mine: &str, theirs: &str) -> Vec<Segment> {
    let old = lines::split(mine);
    let new = lines::split(theirs);
    let old_keys: Vec<&str> = old.iter().map(|line| line.key).collect();
    let new_keys: Vec<&str> = new.iter().map(|line| line.key).collect();
    let deadline = Instant::now() + LINE_DEADLINE;
    let ops =
        capture_diff_slices_deadline(Algorithm::Patience, &old_keys, &new_keys, Some(deadline));
    let mut segments = Vec::new();
    let mut pending: Option<(Range<usize>, Range<usize>)> = None;
    for op in ops {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            if let Some((mine_lines, theirs_lines)) = pending.take() {
                segments.push(Segment::Changed(hunk(&old, mine_lines, &new, theirs_lines)));
            }
            segments.push(Segment::Same(Same {
                text: display(&old[old_range.clone()]),
                lines: old_range.len(),
                source: lines::span(&old, old_range, mine.len()),
            }));
        } else {
            pending = Some(match pending {
                Some((mine_lines, theirs_lines)) => (
                    mine_lines.start..old_range.end,
                    theirs_lines.start..new_range.end,
                ),
                None => (old_range, new_range),
            });
        }
    }
    if let Some((mine_lines, theirs_lines)) = pending {
        segments.push(Segment::Changed(hunk(&old, mine_lines, &new, theirs_lines)));
    }
    segments
}

fn hunk(old: &[Line<'_>], mine: Range<usize>, new: &[Line<'_>], theirs: Range<usize>) -> Hunk {
    let mine_text = display(&old[mine.clone()]);
    let theirs_text = display(&new[theirs.clone()]);
    let (mine_marks, theirs_marks) = inline::marks(&mine_text, &theirs_text);
    Hunk {
        mine: Version {
            lines: mine.len(),
            source: lines::span(old, mine, old.last().map_or(0, |line| line.end)),
            text: mine_text,
            marks: mine_marks,
        },
        theirs: Version {
            lines: theirs.len(),
            source: lines::span(new, theirs, new.last().map_or(0, |line| line.end)),
            text: theirs_text,
            marks: theirs_marks,
        },
    }
}

fn display(lines: &[Line<'_>]) -> String {
    lines
        .iter()
        .map(|line| line.key)
        .collect::<Vec<_>>()
        .join("\n")
}
