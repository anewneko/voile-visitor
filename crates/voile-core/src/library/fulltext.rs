use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params, params_from_iter};

use super::LibraryError;
use super::index::SCHEMA_VERSION;
use super::paths::join;
use super::query::IndexedDocument;

const BUSY_TIMEOUT: Duration = Duration::from_secs(10);
const MMAP_SIZE: i64 = 256 << 20;

pub(crate) struct Candidate {
    pub(crate) id: i64,
    pub(crate) document: IndexedDocument,
    pub(crate) body: String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Filter<'a> {
    pub(crate) terms: &'a [String],
    pub(crate) tags: &'a [String],
    pub(crate) include_archived: bool,
    pub(crate) conceal: bool,
}

type ShardDocument = (String, Option<String>, bool);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Shard {
    first: i64,
    last: i64,
}

pub(crate) struct FulltextReader {
    connection: Connection,
    file: PathBuf,
    root: PathBuf,
}

impl FulltextReader {
    pub(crate) fn open(file: &Path, root: &Path) -> Result<Self, LibraryError> {
        let not_ready = || LibraryError::NotReady {
            path: file.to_path_buf(),
        };
        if !file.is_file() {
            return Err(not_ready());
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection =
            Connection::open_with_flags(file, flags).map_err(|source| LibraryError::Index {
                path: file.to_path_buf(),
                source,
            })?;
        let reader = Self {
            connection,
            file: file.to_path_buf(),
            root: root.to_path_buf(),
        };
        reader
            .connection
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(|error| reader.error(error))?;
        reader
            .connection
            .pragma_update(None, "mmap_size", MMAP_SIZE)
            .map_err(|error| reader.error(error))?;
        if reader.version()?.as_deref() != Some(SCHEMA_VERSION) {
            return Err(not_ready());
        }
        Ok(reader)
    }

    fn version(&self) -> Result<Option<String>, LibraryError> {
        let exists: bool = self
            .connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
                [],
                |row| row.get(0),
            )
            .map_err(|error| self.error(error))?;
        if !exists {
            return Ok(None);
        }
        self.connection
            .query_row("SELECT value FROM meta WHERE key = 'version'", [], |row| {
                row.get(0)
            })
            .optional()
            .map_err(|error| self.error(error))
    }

    pub(crate) fn shards(&self, count: usize, minimum: usize) -> Result<Vec<Shard>, LibraryError> {
        let mut statement = self
            .connection
            .prepare("SELECT id FROM documents WHERE problem IS NULL ORDER BY id")
            .map_err(|error| self.error(error))?;
        let ids: Vec<i64> = statement
            .query_map([], |row| row.get(0))
            .map_err(|error| self.error(error))?
            .collect::<rusqlite::Result<_>>()
            .map_err(|error| self.error(error))?;
        let count = count.min(ids.len() / minimum.max(1)).max(1);
        let size = ids.len().div_ceil(count).max(1);
        Ok(ids
            .chunks(size)
            .filter_map(|chunk| {
                Some(Shard {
                    first: *chunk.first()?,
                    last: *chunk.last()?,
                })
            })
            .collect())
    }

    pub(crate) fn candidates(
        &self,
        filter: &Filter<'_>,
        shard: Shard,
    ) -> Result<Vec<Candidate>, LibraryError> {
        let Filter {
            terms,
            tags,
            include_archived,
            ..
        } = *filter;
        if terms.is_empty() && tags.is_empty() {
            return Ok(Vec::new());
        }
        let mut documents = self.documents(shard, include_archived)?;
        let mut conditions = vec![String::from("rowid BETWEEN ?1 AND ?2")];
        let mut values = vec![Value::Integer(shard.first), Value::Integer(shard.last)];
        if let Some(expression) = trigram_expression(terms) {
            values.push(Value::Text(expression));
            conditions.push(String::from("fulltext MATCH ?3"));
        }
        for tag in tags {
            values.push(Value::Text(super::metadata::tag_key(tag)));
            let n = values.len();
            conditions.push(format!(
                "rowid IN (SELECT document FROM tags WHERE key = ?{n} \
                 OR (key >= ?{n} || '/' AND key < ?{n} || '0'))"
            ));
        }
        let sql = format!(
            "SELECT rowid, body FROM fulltext WHERE {}",
            conditions.join(" AND ")
        );
        let mut statement = self
            .connection
            .prepare(&sql)
            .map_err(|error| self.error(error))?;
        let mut rows = statement
            .query(params_from_iter(values))
            .map_err(|error| self.error(error))?;
        let mut found = Vec::new();
        while let Some(row) = rows.next().map_err(|error| self.error(error))? {
            let id: i64 = row.get(0).map_err(|error| self.error(error))?;
            let Some((relative, title, archived)) = documents.remove(&id) else {
                continue;
            };
            found.push(Candidate {
                id,
                document: IndexedDocument {
                    path: join(&self.root, &relative),
                    relative,
                    title,
                    tags: Vec::new(),
                    archived,
                    problem: None,
                },
                body: row.get(1).map_err(|error| self.error(error))?,
            });
        }
        Ok(found)
    }

    fn documents(
        &self,
        shard: Shard,
        include_archived: bool,
    ) -> Result<HashMap<i64, ShardDocument>, LibraryError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, path, title, archived FROM documents \
                 WHERE problem IS NULL AND id BETWEEN ?1 AND ?2 AND (archived = 0 OR ?3)",
            )
            .map_err(|error| self.error(error))?;
        statement
            .query_map(params![shard.first, shard.last, include_archived], |row| {
                Ok((row.get(0)?, (row.get(1)?, row.get(2)?, row.get(3)?)))
            })
            .map_err(|error| self.error(error))?
            .collect::<rusqlite::Result<_>>()
            .map_err(|error| self.error(error))
    }

    pub(crate) fn tags(&self, id: i64) -> Result<Vec<String>, LibraryError> {
        let mut statement = self
            .connection
            .prepare("SELECT tag FROM tags WHERE document = ?1 ORDER BY position")
            .map_err(|error| self.error(error))?;
        statement
            .query_map([id], |row| row.get(0))
            .map_err(|error| self.error(error))?
            .collect::<rusqlite::Result<_>>()
            .map_err(|error| self.error(error))
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn error(&self, source: rusqlite::Error) -> LibraryError {
        LibraryError::Index {
            path: self.file.clone(),
            source,
        }
    }
}

fn trigram_expression(terms: &[String]) -> Option<String> {
    let mut grams: Vec<String> = Vec::new();
    for term in terms {
        let chars: Vec<char> = term.chars().collect();
        for window in chars.windows(3) {
            let gram: String = window.iter().collect();
            let quoted = format!("\"{}\"", gram.replace('"', "\"\""));
            if !grams.contains(&quoted) {
                grams.push(quoted);
            }
        }
    }
    (!grams.is_empty()).then(|| grams.join(" AND "))
}
