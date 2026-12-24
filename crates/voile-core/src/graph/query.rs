use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::dest::resolve;
use super::extract::{LinkKind, links};
use super::has_anchor;
use crate::document::Document;
use crate::library::{
    FulltextReader, IndexedDocument, LibraryEntry, LibraryError, Metadata, Registry, join,
    relative_key, relative_to,
};
use crate::link::{anchors, slug};

/// 反向連結：一份連到這裡的文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlink {
    /// 連到這裡的文件（不含標籤）。
    pub document: IndexedDocument,
    /// 它連到這裡的連結數（含帶錨點的連結）。
    pub count: usize,
    /// 第一個連結在它原文中的位元組偏移（索引當時）。
    pub first: usize,
}

/// 斷鏈的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrokenReason {
    /// 連結指向的檔案不存在。
    Missing,
    /// 檔案存在，但沒有連結指定的錨點（標題）。
    Anchor,
}

/// 斷鏈指向的目標。同一個書庫裡目標相同的斷鏈可以一起修復（[`super::plan_repair`]）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BrokenTarget {
    /// 連結指向的檔案（絕對路徑）。
    pub path: PathBuf,
    /// 找不到標題時是解碼後的錨點；找不到檔案時為 `None`，指定不同標題的連結也算同一個目標。
    pub heading: Option<String>,
}

impl BrokenTarget {
    fn new(path: PathBuf, anchor: Option<&str>, reason: BrokenReason) -> Self {
        let heading = match reason {
            BrokenReason::Missing => None,
            BrokenReason::Anchor => anchor.map(str::to_owned),
        };
        Self { path, heading }
    }

    pub(super) fn takes(&self, anchor: Option<&str>) -> bool {
        match (&self.heading, anchor) {
            (None, _) => true,
            (Some(heading), Some(anchor)) => heading == anchor || slug(heading) == slug(anchor),
            (Some(_), None) => false,
        }
    }
}

/// 一個斷掉的連結。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLink {
    /// 連結所在的文件。
    pub source: PathBuf,
    /// 連結所在的文件相對於書庫根目錄的路徑，以 `/` 分隔。
    pub relative: String,
    /// 連結所在文件的標題（frontmatter 的 `title` 或第一個一級標題）；都沒有時為 `None`。
    pub title: Option<String>,
    /// 連結目標，和 [`super::Link::dest`] 相同（渲染層拿到的連結字串）。
    pub dest: String,
    /// 連結在原文中的位元組偏移。
    pub start: usize,
    /// 原因。
    pub reason: BrokenReason,
    /// 指向的目標，用來和其他斷鏈一起修復。
    pub target: BrokenTarget,
}

/// 書庫內連到 `path` 的文件，依相對路徑排序；不含 `path` 自己。`path` 不在任何書庫內時為 `None`。
///
/// 每次呼叫各自開啟索引的唯讀連線，用完即關。
pub fn backlinks(registry: &Registry, path: &Path) -> Result<Option<Vec<Backlink>>, LibraryError> {
    let Some(entry) = registry.library_of(path) else {
        return Ok(None);
    };
    let Some(relative) = entry.relative(path).filter(|relative| !relative.is_empty()) else {
        return Ok(None);
    };
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
    let referrers = reader.referrers(&relative)?;
    Ok(Some(
        referrers
            .into_iter()
            .map(|referrer| Backlink {
                document: referrer.document,
                count: referrer.count,
                first: referrer.first,
            })
            .collect(),
    ))
}

/// 列出書庫內所有斷鏈，依文件的相對路徑與連結位置排序。內容以索引為準。
///
/// 目標不在索引內（例如非 Markdown 檔、被跳過的資料夾）時查看磁碟上是否存在，不檢查錨點。
pub fn broken_links(
    registry: &Registry,
    entry: &LibraryEntry,
) -> Result<Vec<BrokenLink>, LibraryError> {
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
    let mut checker = Checker::new(&reader);
    let mut broken = Vec::new();
    for item in reader.all_links()? {
        let link = item.link;
        if let Some(reason) = checker.reason(&link.target, link.anchor.as_deref())? {
            broken.push(BrokenLink {
                source: join(entry.root(), &item.source),
                relative: item.source,
                title: item.title,
                dest: link.dest,
                start: link.start,
                reason,
                target: BrokenTarget::new(
                    join(entry.root(), &link.target),
                    link.anchor.as_deref(),
                    reason,
                ),
            });
        }
    }
    Ok(broken)
}

/// 檢查文件目前內容（可以是還沒存檔的編輯）中的連結，回傳斷掉的連結，依原文順序。
///
/// 只檢查連到同一個書庫內的連結；`path` 不在任何書庫內時回傳空的清單。連到自己的錨點用 `document`
/// 檢查，其他文件以索引為準。
pub fn check(
    document: &Document,
    path: &Path,
    registry: &Registry,
) -> Result<Vec<BrokenLink>, LibraryError> {
    let Some(entry) = registry.library_of(path) else {
        return Ok(Vec::new());
    };
    let Some(relative) = entry.relative(path).filter(|relative| !relative.is_empty()) else {
        return Ok(Vec::new());
    };
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
    let mut checker = Checker::new(&reader);
    let own: Vec<String> = anchors(document)
        .into_iter()
        .map(|anchor| anchor.name)
        .collect();
    checker.known.insert(relative_key(&relative), Some(own));
    let title = Metadata::parse(document.source()).title;
    let mut broken = Vec::new();
    for link in links(document) {
        if link.kind == LinkKind::Image {
            continue;
        }
        let Some(resolved) = resolve(&link.dest, path, Some(entry.root())) else {
            continue;
        };
        let Some(target) = relative_to(entry.root(), &resolved.path) else {
            continue;
        };
        let target = if resolved.same_document {
            relative.clone()
        } else {
            target
        };
        if target.is_empty() {
            continue;
        }
        if let Some(reason) = checker.reason(&target, resolved.anchor.as_deref())? {
            broken.push(BrokenLink {
                source: path.to_path_buf(),
                relative: relative.clone(),
                title: title.clone(),
                dest: link.dest,
                start: link.span.start,
                reason,
                target: BrokenTarget::new(
                    join(entry.root(), &target),
                    resolved.anchor.as_deref(),
                    reason,
                ),
            });
        }
    }
    Ok(broken)
}

pub(super) struct Checker<'a> {
    reader: &'a FulltextReader,
    known: HashMap<String, Option<Vec<String>>>,
    on_disk: HashMap<String, bool>,
}

impl<'a> Checker<'a> {
    pub(super) fn new(reader: &'a FulltextReader) -> Self {
        Self {
            reader,
            known: HashMap::new(),
            on_disk: HashMap::new(),
        }
    }

    pub(super) fn reason(
        &mut self,
        target: &str,
        anchor: Option<&str>,
    ) -> Result<Option<BrokenReason>, LibraryError> {
        let key = relative_key(target);
        if !self.known.contains_key(&key) {
            let found = self.reader.anchors_of(target)?;
            self.known.insert(key.clone(), found);
        }
        match (&self.known[&key], anchor) {
            (Some(names), Some(anchor)) if !has_anchor(names, anchor) => {
                Ok(Some(BrokenReason::Anchor))
            }
            (Some(_), _) => Ok(None),
            (None, _) => {
                let root = self.reader.root();
                let exists = *self
                    .on_disk
                    .entry(key)
                    .or_insert_with(|| join(root, target).exists());
                Ok((!exists).then_some(BrokenReason::Missing))
            }
        }
    }
}
