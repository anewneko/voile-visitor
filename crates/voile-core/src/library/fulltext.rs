use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params_from_iter};

use super::LibraryError;
use super::index::SCHEMA_VERSION;
use super::paths::join;
use super::query::IndexedDocument;

const BUSY_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) struct Candidate {
    pub(crate) id: i64,
    pub(crate) document: IndexedDocument,
    pub(crate) body: String,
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

    pub(crate) fn candidates(
        &self,
        terms: &[String],
        tags: &[String],
    ) -> Result<Vec<Candidate>, LibraryError> {
        if terms.is_empty() && tags.is_empty() {
            return Ok(Vec::new());
        }
        let mut sql = String::from(
            "SELECT d.id, d.path, d.title, f.body FROM documents d \
             JOIN fulltext f ON f.rowid = d.id WHERE d.problem IS NULL",
        );
        let mut values = Vec::with_capacity(terms.len() + tags.len());
        for term in terms {
            let (pattern, escape) = like_pattern(term);
            values.push(Value::Text(pattern));
            let n = values.len();
            write!(
                sql,
                " AND d.id IN (SELECT rowid FROM fulltext WHERE body LIKE ?{n}{escape} \
                 UNION SELECT rowid FROM fulltext WHERE path LIKE ?{n}{escape})"
            )
            .expect("寫入 String 不會失敗");
        }
        for tag in tags {
            values.push(Value::Text(tag.clone()));
            let n = values.len();
            write!(
                sql,
                " AND d.id IN (SELECT document FROM tags WHERE tag = ?{n})"
            )
            .expect("寫入 String 不會失敗");
        }
        let mut statement = self
            .connection
            .prepare(&sql)
            .map_err(|error| self.error(error))?;
        let rows = statement
            .query_map(params_from_iter(values), |row| {
                let relative: String = row.get(1)?;
                Ok(Candidate {
                    id: row.get(0)?,
                    document: IndexedDocument {
                        path: join(&self.root, &relative),
                        relative,
                        title: row.get(2)?,
                        tags: Vec::new(),
                        problem: None,
                    },
                    body: row.get(3)?,
                })
            })
            .map_err(|error| self.error(error))?;
        rows.collect::<rusqlite::Result<_>>()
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

    fn error(&self, source: rusqlite::Error) -> LibraryError {
        LibraryError::Index {
            path: self.file.clone(),
            source,
        }
    }
}

fn like_pattern(term: &str) -> (String, &'static str) {
    if !term.contains(['%', '_', '\\']) {
        return (format!("%{term}%"), "");
    }
    let mut pattern = String::from("%");
    for ch in term.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    (pattern, " ESCAPE '\\'")
}
