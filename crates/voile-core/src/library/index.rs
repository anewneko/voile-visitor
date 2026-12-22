use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use super::LibraryError;
use super::links::{self, HeadingRecord, LinkRecord};
use super::paths::{path_key, relative_key};

pub(crate) const SCHEMA_VERSION: &str = "6";
const BUSY_TIMEOUT: Duration = Duration::from_secs(10);
const SIDE_FILES: [&str; 2] = ["-wal", "-shm"];

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS documents (
    id INTEGER PRIMARY KEY,
    key TEXT NOT NULL UNIQUE,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    title TEXT,
    problem TEXT,
    archived INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS tags (
    document INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    tag TEXT NOT NULL,
    key TEXT NOT NULL,
    PRIMARY KEY (document, position)
);
CREATE INDEX IF NOT EXISTS tags_by_key ON tags(key);
CREATE VIRTUAL TABLE IF NOT EXISTS fulltext USING fts5(
    path, body, tokenize = 'trigram', detail = none
);
CREATE TRIGGER IF NOT EXISTS documents_fulltext_delete AFTER DELETE ON documents BEGIN
    DELETE FROM fulltext WHERE rowid = old.id;
END;
";

const DROP: &str = "
DROP TABLE IF EXISTS moves;
DROP TABLE IF EXISTS links;
DROP TABLE IF EXISTS anchors;
DROP TABLE IF EXISTS fulltext;
DROP TABLE IF EXISTS tags;
DROP TABLE IF EXISTS documents;
DROP TABLE IF EXISTS meta;
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub(crate) size: u64,
    pub(crate) modified: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) path: String,
    pub(crate) stamp: Stamp,
    pub(crate) title: Option<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) archived: bool,
    pub(crate) problem: Option<String>,
    pub(crate) body: String,
    pub(crate) links: Vec<LinkRecord>,
    pub(crate) anchors: Vec<HeadingRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    Upsert(Record),
    Remove(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opened {
    Existing,
    Created,
    Rebuilt,
}

pub(crate) struct Index {
    connection: Connection,
    file: PathBuf,
}

impl Index {
    pub(crate) fn open(file: &Path, root: &Path) -> Result<(Self, Opened), LibraryError> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|source| LibraryError::Io {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        let existed = file.exists();
        match Self::try_open(file, root) {
            Ok((index, reset)) => {
                let opened = match (existed, reset) {
                    (false, _) => Opened::Created,
                    (true, false) => Opened::Existing,
                    (true, true) => Opened::Rebuilt,
                };
                Ok((index, opened))
            }
            Err(error) if is_busy(&error) => Err(index_error(file, error)),
            Err(_) => {
                remove_files(file)?;
                let (index, _) = Self::try_open(file, root).map_err(|e| index_error(file, e))?;
                Ok((index, Opened::Rebuilt))
            }
        }
    }

    fn try_open(file: &Path, root: &Path) -> rusqlite::Result<(Self, bool)> {
        let connection = Connection::open(file)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let check: String = connection.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        if check != "ok" {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
                Some(check),
            ));
        }
        let mut index = Self {
            connection,
            file: file.to_path_buf(),
        };
        let expected_root = path_key(root);
        let valid = index.meta("version")?.as_deref() == Some(SCHEMA_VERSION)
            && index.meta("root")?.as_deref() == Some(expected_root.as_str());
        if !valid {
            index.reset(&expected_root)?;
        }
        Ok((index, !valid))
    }

    fn meta(&self, key: &str) -> rusqlite::Result<Option<String>> {
        let exists: bool = self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
            [],
            |row| row.get(0),
        )?;
        if !exists {
            return Ok(None);
        }
        self.connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
    }

    fn reset(&mut self, root_key: &str) -> rusqlite::Result<()> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        transaction.execute_batch(DROP)?;
        transaction.execute_batch(SCHEMA)?;
        transaction.execute_batch(links::SCHEMA)?;
        transaction.execute_batch(super::moves::SCHEMA)?;
        transaction.execute(
            "INSERT INTO meta (key, value) VALUES ('version', ?1), ('root', ?2)",
            [SCHEMA_VERSION, root_key],
        )?;
        transaction.commit()
    }

    pub(crate) fn clear(&self) -> Result<(), LibraryError> {
        self.connection
            .execute("DELETE FROM documents", [])
            .map(drop)
            .map_err(|error| self.error(error))
    }

    pub(crate) fn stamps(&self) -> Result<HashMap<String, (String, Stamp)>, LibraryError> {
        let mut statement = self
            .connection
            .prepare("SELECT key, path, size, modified FROM documents")
            .map_err(|error| self.error(error))?;
        let rows = statement
            .query_map([], |row| {
                let size: i64 = row.get(2)?;
                Ok((
                    row.get::<_, String>(0)?,
                    (
                        row.get::<_, String>(1)?,
                        Stamp {
                            size: u64::try_from(size).unwrap_or(0),
                            modified: row.get(3)?,
                        },
                    ),
                ))
            })
            .map_err(|error| self.error(error))?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(|error| self.error(error))
    }

    pub(crate) fn write(&mut self, changes: &[Change]) -> Result<(), LibraryError> {
        if changes.is_empty() {
            return Ok(());
        }
        let file = self.file.clone();
        let fail = |error| index_error(&file, error);
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(fail)?;
        for change in changes {
            match change {
                Change::Upsert(record) => upsert(&transaction, record).map_err(fail)?,
                Change::Remove(path) => {
                    transaction
                        .execute("DELETE FROM documents WHERE key = ?1", [relative_key(path)])
                        .map_err(fail)?;
                }
            }
        }
        transaction.commit().map_err(fail)
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn error(&self, source: rusqlite::Error) -> LibraryError {
        index_error(&self.file, source)
    }
}

fn upsert(transaction: &rusqlite::Transaction<'_>, record: &Record) -> rusqlite::Result<()> {
    let id: i64 = transaction.query_row(
        "INSERT INTO documents (key, path, size, modified, title, problem, archived)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (key) DO UPDATE SET path = excluded.path, size = excluded.size,
             modified = excluded.modified, title = excluded.title, problem = excluded.problem,
             archived = excluded.archived
         RETURNING id",
        params![
            relative_key(&record.path),
            record.path,
            i64::try_from(record.stamp.size).unwrap_or(i64::MAX),
            record.stamp.modified,
            record.title,
            record.problem,
            record.archived,
        ],
        |row| row.get(0),
    )?;
    transaction.execute("DELETE FROM fulltext WHERE rowid = ?1", [id])?;
    transaction.execute(
        "INSERT INTO fulltext (rowid, path, body) VALUES (?1, ?2, ?3)",
        params![id, record.path, record.body],
    )?;
    transaction.execute("DELETE FROM tags WHERE document = ?1", [id])?;
    let mut insert = transaction
        .prepare("INSERT INTO tags (document, position, tag, key) VALUES (?1, ?2, ?3, ?4)")?;
    for (position, tag) in record.tags.iter().enumerate() {
        insert.execute(params![
            id,
            i64::try_from(position).unwrap_or(i64::MAX),
            tag,
            super::metadata::tag_key(tag)
        ])?;
    }
    links::write(transaction, id, &record.links, &record.anchors)
}

fn is_busy(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::CannotOpen)
    )
}

fn remove_files(file: &Path) -> Result<(), LibraryError> {
    let mut targets = vec![file.to_path_buf()];
    for suffix in SIDE_FILES {
        let mut name = file.as_os_str().to_owned();
        name.push(suffix);
        targets.push(PathBuf::from(name));
    }
    for target in targets {
        match fs::remove_file(&target) {
            Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
                return Err(LibraryError::Io {
                    path: target,
                    source,
                });
            }
            _ => {}
        }
    }
    Ok(())
}

fn index_error(file: &Path, source: rusqlite::Error) -> LibraryError {
    LibraryError::Index {
        path: file.to_path_buf(),
        source,
    }
}
