use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Row};

use super::LibraryError;
use super::index::{Index, Stamp};
use super::paths::{join, relative_key};

/// 索引中的一份文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedDocument {
    /// 絕對路徑。
    pub path: PathBuf,
    /// 相對於書庫根目錄的路徑，以 `/` 分隔。
    pub relative: String,
    /// frontmatter 的 `title` 或第一個一級標題；都沒有時為 `None`（見 [`IndexedDocument::display_title`]）。
    pub title: Option<String>,
    /// frontmatter 的 `tags`，依原本順序。
    pub tags: Vec<String>,
    /// 是否已歸檔（frontmatter 的 `archived: true`）。
    pub archived: bool,
    /// 無法解析時的原因（例如不是 UTF-8 文字）；文件仍會列入索引。
    pub problem: Option<String>,
}

impl IndexedDocument {
    /// 顯示用的標題：[`IndexedDocument::title`]，沒有時用不含副檔名的檔名。
    pub fn display_title(&self) -> String {
        self.title.clone().unwrap_or_else(|| {
            self.path.file_stem().map_or_else(
                || self.relative.clone(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        })
    }
}

pub(crate) fn stamp_of(index: &Index, relative: &str) -> Result<Option<Stamp>, LibraryError> {
    index
        .connection()
        .query_row(
            "SELECT size, modified FROM documents WHERE key = ?1",
            [relative_key(relative)],
            |row| {
                let size: i64 = row.get(0)?;
                Ok(Stamp {
                    size: u64::try_from(size).unwrap_or(0),
                    modified: row.get(1)?,
                })
            },
        )
        .optional()
        .map_err(|error| index.error(error))
}

pub(crate) fn count(index: &Index) -> Result<usize, LibraryError> {
    let count: i64 = index
        .connection()
        .query_row("SELECT COUNT(*) FROM documents", [], |row| row.get(0))
        .map_err(|error| index.error(error))?;
    Ok(usize::try_from(count).unwrap_or(0))
}

pub(crate) fn archived_count(index: &Index) -> Result<usize, LibraryError> {
    let count: i64 = index
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM documents WHERE archived <> 0",
            [],
            |row| row.get(0),
        )
        .map_err(|error| index.error(error))?;
    Ok(usize::try_from(count).unwrap_or(0))
}

pub(crate) fn documents(index: &Index, root: &Path) -> Result<Vec<IndexedDocument>, LibraryError> {
    let fail = |error| index.error(error);
    let connection = index.connection();
    let mut tags: HashMap<i64, Vec<String>> = HashMap::new();
    let mut statement = connection
        .prepare("SELECT document, tag FROM tags ORDER BY document, position")
        .map_err(fail)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(fail)?;
    for row in rows {
        let (id, tag) = row.map_err(fail)?;
        tags.entry(id).or_default().push(tag);
    }
    let mut statement = connection
        .prepare("SELECT id, path, title, problem, archived FROM documents ORDER BY key")
        .map_err(fail)?;
    let rows = statement
        .query_map([], |row| document_row(row, root))
        .map_err(fail)?;
    rows.map(|row| {
        row.map(|(id, mut document)| {
            document.tags = tags.remove(&id).unwrap_or_default();
            document
        })
        .map_err(fail)
    })
    .collect()
}

pub(crate) fn document(
    index: &Index,
    root: &Path,
    relative: &str,
) -> Result<Option<IndexedDocument>, LibraryError> {
    let fail = |error| index.error(error);
    let connection = index.connection();
    let found = connection
        .query_row(
            "SELECT id, path, title, problem, archived FROM documents WHERE key = ?1",
            [relative_key(relative)],
            |row| document_row(row, root),
        )
        .optional()
        .map_err(fail)?;
    let Some((id, mut document)) = found else {
        return Ok(None);
    };
    let mut statement = connection
        .prepare("SELECT tag FROM tags WHERE document = ?1 ORDER BY position")
        .map_err(fail)?;
    document.tags = statement
        .query_map([id], |row| row.get(0))
        .map_err(fail)?
        .collect::<rusqlite::Result<_>>()
        .map_err(fail)?;
    Ok(Some(document))
}

fn document_row(row: &Row<'_>, root: &Path) -> rusqlite::Result<(i64, IndexedDocument)> {
    let relative: String = row.get(1)?;
    Ok((
        row.get(0)?,
        IndexedDocument {
            path: join(root, &relative),
            relative,
            title: row.get(2)?,
            tags: Vec::new(),
            archived: row.get(4)?,
            problem: row.get(3)?,
        },
    ))
}
