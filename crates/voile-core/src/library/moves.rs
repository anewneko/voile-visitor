use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Params, params};

use super::LibraryError;
use super::fulltext::FulltextReader;
use super::index::Index;
use super::paths::{join, relative_key};
use super::registry::{LibraryEntry, Registry};
use crate::disk::reach;
use crate::draft::ContentHash;

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS moves (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,
    source_key TEXT NOT NULL,
    target TEXT NOT NULL,
    base TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS moves_by_source ON moves(source_key);
";

const KEEP: Duration = Duration::from_hours(30 * 24);

/// 書庫索引記下的一次移動或改名（由 [`crate::graph::execute`] 在搬檔前寫入，保留 30 天）。
///
/// 給已經開著那份文件的程式（例如 GUI 的分頁與瀏覽歷史）找到它的新位置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveRecord {
    /// 紀錄的序號，越新越大，不會重複使用。
    pub id: i64,
    /// 原本的位置（絕對路徑）。
    pub from: PathBuf,
    /// 新位置（絕對路徑）。
    pub to: PathBuf,
    /// 移動前（規劃移動時）檔案內容的雜湊值。
    pub base: ContentHash,
}

/// 書庫 `entry` 中序號大於 `after` 的移動紀錄，由舊到新。
///
/// 每次呼叫各自開啟索引的連線，用完即關；索引還沒建立時回傳 [`LibraryError::NotReady`]。
pub fn moves_after(
    registry: &Registry,
    entry: &LibraryEntry,
    after: i64,
) -> Result<Vec<MoveRecord>, LibraryError> {
    let file = registry.index_file(entry);
    reach(&file);
    let reader = FulltextReader::open(&file, entry.root())?;
    select(&reader, "WHERE id > ?1 ORDER BY id", params![after])
}

/// 從 `from` 移走、而且移動前內容的雜湊值是 `base` 的最新一筆移動紀錄。
///
/// `from` 不在任何書庫內時為 `None`。連線方式同 [`moves_after`]。
pub fn find_move(
    registry: &Registry,
    from: &Path,
    base: ContentHash,
) -> Result<Option<MoveRecord>, LibraryError> {
    let Some(entry) = registry.library_of(from) else {
        return Ok(None);
    };
    let Some(relative) = entry.relative(from).filter(|relative| !relative.is_empty()) else {
        return Ok(None);
    };
    let file = registry.index_file(entry);
    reach(&file);
    let reader = FulltextReader::open(&file, entry.root())?;
    let found = select(
        &reader,
        "WHERE source_key = ?1 AND base = ?2 ORDER BY id DESC LIMIT 1",
        params![relative_key(&relative), base.to_hex()],
    )?;
    Ok(found.into_iter().next())
}

pub(crate) fn record(
    index: &Index,
    from: &str,
    to: &str,
    base: ContentHash,
) -> Result<i64, LibraryError> {
    let now = seconds(SystemTime::now());
    let oldest = now - i64::try_from(KEEP.as_secs()).unwrap_or(i64::MAX);
    let connection = index.connection();
    connection
        .execute("DELETE FROM moves WHERE at < ?1", [oldest])
        .and_then(|_| {
            connection.query_row(
                "INSERT INTO moves (source, source_key, target, base, at)
                 VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id",
                params![from, relative_key(from), to, base.to_hex(), now],
                |row| row.get(0),
            )
        })
        .map_err(|error| index.error(error))
}

pub(crate) fn forget(index: &Index, id: i64) -> Result<(), LibraryError> {
    index
        .connection()
        .execute("DELETE FROM moves WHERE id = ?1", [id])
        .map(drop)
        .map_err(|error| index.error(error))
}

fn select(
    reader: &FulltextReader,
    condition: &str,
    arguments: impl Params,
) -> Result<Vec<MoveRecord>, LibraryError> {
    let sql = format!("SELECT id, source, target, base FROM moves {condition}");
    let mut statement = reader
        .connection()
        .prepare(&sql)
        .map_err(|error| reader.error(error))?;
    let rows = statement
        .query_map(arguments, |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| reader.error(error))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| reader.error(error))?;
    let root = reader.root();
    Ok(rows
        .into_iter()
        .filter_map(|(id, from, to, base)| {
            Some(MoveRecord {
                id,
                from: join(root, &from),
                to: join(root, &to),
                base: ContentHash::from_hex(&base)?,
            })
        })
        .collect())
}

fn seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |elapsed| {
        i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
    })
}
