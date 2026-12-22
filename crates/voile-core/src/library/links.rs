use rusqlite::{OptionalExtension, Transaction, params};

use super::LibraryError;
use super::fulltext::FulltextReader;
use super::paths::{join, relative_key};
use super::query::IndexedDocument;

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS links (
    document INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    target TEXT NOT NULL,
    target_key TEXT NOT NULL,
    anchor TEXT,
    start INTEGER NOT NULL,
    dest TEXT NOT NULL,
    PRIMARY KEY (document, position)
);
CREATE INDEX IF NOT EXISTS links_by_target ON links(target_key);
CREATE TABLE IF NOT EXISTS anchors (
    document INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    name TEXT NOT NULL,
    level INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (document, position)
);
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeadingRecord {
    pub(crate) name: String,
    pub(crate) level: u8,
    pub(crate) text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkRecord {
    pub(crate) target: String,
    pub(crate) anchor: Option<String>,
    pub(crate) start: usize,
    pub(crate) dest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceLink {
    pub(crate) source: String,
    pub(crate) title: Option<String>,
    pub(crate) link: LinkRecord,
}

pub(crate) struct Referrer {
    pub(crate) document: IndexedDocument,
    pub(crate) count: usize,
    pub(crate) first: usize,
}

pub(crate) fn write(
    transaction: &Transaction<'_>,
    id: i64,
    links: &[LinkRecord],
    anchors: &[HeadingRecord],
) -> rusqlite::Result<()> {
    transaction.execute("DELETE FROM links WHERE document = ?1", [id])?;
    transaction.execute("DELETE FROM anchors WHERE document = ?1", [id])?;
    let mut insert = transaction.prepare(
        "INSERT INTO links (document, position, target, target_key, anchor, start, dest)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (position, link) in links.iter().enumerate() {
        insert.execute(params![
            id,
            to_i64(position),
            link.target,
            relative_key(&link.target),
            link.anchor,
            to_i64(link.start),
            link.dest,
        ])?;
    }
    let mut insert = transaction.prepare(
        "INSERT INTO anchors (document, position, name, level, text) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (position, anchor) in anchors.iter().enumerate() {
        insert.execute(params![
            id,
            to_i64(position),
            anchor.name,
            anchor.level,
            anchor.text
        ])?;
    }
    Ok(())
}

impl FulltextReader {
    pub(crate) fn referrers(&self, target: &str) -> Result<Vec<Referrer>, LibraryError> {
        let key = relative_key(target);
        let mut statement = self
            .connection()
            .prepare(
                "SELECT d.path, d.title, d.problem, COUNT(*), MIN(l.start), d.archived \
                 FROM links l JOIN documents d ON d.id = l.document \
                 WHERE l.target_key = ?1 AND d.key != ?1 \
                 GROUP BY d.id ORDER BY d.key",
            )
            .map_err(|error| self.error(error))?;
        statement
            .query_map([key], |row| {
                let relative: String = row.get(0)?;
                Ok(Referrer {
                    document: IndexedDocument {
                        path: join(self.root(), &relative),
                        relative,
                        title: row.get(1)?,
                        tags: Vec::new(),
                        archived: row.get(5)?,
                        problem: row.get(2)?,
                    },
                    count: from_i64(row.get(3)?),
                    first: from_i64(row.get(4)?),
                })
            })
            .map_err(|error| self.error(error))?
            .collect::<rusqlite::Result<_>>()
            .map_err(|error| self.error(error))
    }

    pub(crate) fn all_links(&self) -> Result<Vec<SourceLink>, LibraryError> {
        let mut statement = self
            .connection()
            .prepare(
                "SELECT d.path, l.target, l.anchor, l.start, l.dest, d.title \
                 FROM links l JOIN documents d ON d.id = l.document \
                 ORDER BY d.key, l.position",
            )
            .map_err(|error| self.error(error))?;
        statement
            .query_map([], |row| {
                Ok(SourceLink {
                    source: row.get(0)?,
                    title: row.get(5)?,
                    link: LinkRecord {
                        target: row.get(1)?,
                        anchor: row.get(2)?,
                        start: from_i64(row.get(3)?),
                        dest: row.get(4)?,
                    },
                })
            })
            .map_err(|error| self.error(error))?
            .collect::<rusqlite::Result<_>>()
            .map_err(|error| self.error(error))
    }

    pub(crate) fn anchors_of(&self, relative: &str) -> Result<Option<Vec<String>>, LibraryError> {
        let id: Option<i64> = self
            .connection()
            .query_row(
                "SELECT id FROM documents WHERE key = ?1",
                [relative_key(relative)],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| self.error(error))?;
        let Some(id) = id else {
            return Ok(None);
        };
        let mut statement = self
            .connection()
            .prepare("SELECT name FROM anchors WHERE document = ?1 ORDER BY position")
            .map_err(|error| self.error(error))?;
        statement
            .query_map([id], |row| row.get(0))
            .map_err(|error| self.error(error))?
            .collect::<rusqlite::Result<_>>()
            .map(Some)
            .map_err(|error| self.error(error))
    }
}

fn to_i64(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn from_i64(value: i64) -> usize {
    usize::try_from(value).unwrap_or(0)
}
