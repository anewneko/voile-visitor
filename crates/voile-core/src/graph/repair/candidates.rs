use std::cmp::Reverse;
use std::path::Path;

use super::similar::likeness;
use crate::document::Document;
use crate::graph::headings;
use crate::library::{IndexedDocument, relative_key};
use crate::link::slug;

const LIMIT: usize = 20;

/// 可能是連結原本要連到的文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentCandidate {
    /// 文件（不含標籤）。
    pub document: IndexedDocument,
    /// 檔名和不見的檔案相同（不分大小寫）；否則只是相近。
    pub same_name: bool,
}

/// 可能是連結原本要連到的標題。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingCandidate {
    /// 標題的錨點。
    pub anchor: String,
    /// 標題的純文字。
    pub text: String,
    /// 標題層級（1～6）。
    pub level: u8,
}

/// 修復斷鏈時可以選的新目標，最可能的排前面。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Candidates {
    /// 找不到檔案：同一個書庫裡檔名相同或相近的文件。
    Documents(Vec<DocumentCandidate>),
    /// 找不到標題：同一份文件裡相近的標題。
    Headings(Vec<HeadingCandidate>),
}

impl Candidates {
    /// 有幾個候選。
    pub fn len(&self) -> usize {
        match self {
            Self::Documents(found) => found.len(),
            Self::Headings(found) => found.len(),
        }
    }

    /// 是否沒有任何候選。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 第 `index` 個候選代表的新目標。
    pub fn replacement(&self, index: usize) -> Option<super::Replacement> {
        Some(match self {
            Self::Documents(found) => {
                super::Replacement::Document(found.get(index)?.document.path.clone())
            }
            Self::Headings(found) => super::Replacement::Heading(found.get(index)?.anchor.clone()),
        })
    }
}

pub(super) fn documents(all: &[IndexedDocument], missing: &str) -> (Candidates, usize) {
    let name = name_of(missing);
    let folder = folder_of(missing);
    let mut scored: Vec<(Reverse<usize>, Reverse<usize>, DocumentCandidate)> = all
        .iter()
        .filter_map(|document| {
            let other = name_of(&document.relative);
            let same_name = relative_key(other) == relative_key(name);
            let score = if same_name {
                usize::MAX
            } else {
                likeness(stem_of(other), stem_of(name))?
            };
            let nearness = shared_folders(folder, folder_of(&document.relative));
            let candidate = DocumentCandidate {
                document: document.clone(),
                same_name,
            };
            Some((Reverse(score), Reverse(nearness), candidate))
        })
        .collect();
    scored.sort_by(|a, b| {
        (a.0, a.1, &a.2.document.relative).cmp(&(b.0, b.1, &b.2.document.relative))
    });
    let omitted = scored.len().saturating_sub(LIMIT);
    let found = scored.into_iter().take(LIMIT).map(|found| found.2);
    (Candidates::Documents(found.collect()), omitted)
}

pub(super) fn sections(source: &str, missing: &str) -> (Candidates, usize) {
    let wanted = slug(missing);
    let mut scored: Vec<(Reverse<usize>, HeadingCandidate)> = headings(&Document::new(source))
        .into_iter()
        .filter(|heading| !heading.name.is_empty())
        .filter_map(|heading| {
            let by_name = likeness(&heading.name, &wanted);
            let score = by_name.max(likeness(&heading.text, missing))?;
            let candidate = HeadingCandidate {
                anchor: heading.name,
                text: heading.text,
                level: heading.level,
            };
            Some((Reverse(score), candidate))
        })
        .collect();
    scored.sort_by_key(|found| found.0);
    let omitted = scored.len().saturating_sub(LIMIT);
    let found = scored.into_iter().take(LIMIT).map(|found| found.1);
    (Candidates::Headings(found.collect()), omitted)
}

fn name_of(relative: &str) -> &str {
    relative.rsplit('/').next().unwrap_or(relative)
}

fn folder_of(relative: &str) -> &str {
    relative.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn stem_of(name: &str) -> &str {
    Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name)
}

fn shared_folders(a: &str, b: &str) -> usize {
    let (a, b) = (relative_key(a), relative_key(b));
    let shared = a
        .split('/')
        .zip(b.split('/'))
        .take_while(|(a, b)| a == b)
        .count();
    if a == b { shared + 1 } else { shared }
}
