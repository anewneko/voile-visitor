use std::collections::{HashMap, HashSet};

use crate::language::Reason;
use crate::library::{FulltextReader, LibraryEntry, LibraryError, Registry, Scope, tag_key};

/// 標籤列表中的一個標籤。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// 顯示的寫法：同一個標籤有多種寫法時，用最多文件使用的那一種（同數取字典序最前）。
    pub name: String,
    /// 有這個標籤或其下層標籤（`name/…`）的文件數。
    pub documents: usize,
}

/// [`list_tags`] 的結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagList {
    /// 所有標籤，依比對鍵（不分大小寫）排序，所以下層標籤緊跟在上層之後。
    /// 只有下層標籤（例如 `a/b`）時，上層（`a`）也會列出。
    pub tags: Vec<Tag>,
    /// 無法讀取的書庫與原因（例如索引尚未建立），其他書庫照常列出。
    pub problems: Vec<(LibraryEntry, Reason)>,
}

#[derive(Default)]
struct Tally {
    documents: HashSet<(usize, i64)>,
    exact: HashMap<String, usize>,
    derived: HashMap<String, usize>,
}

/// 列出 `scope` 範圍內書庫的所有標籤與文件數；`include_archived` 為 `false` 時不計已歸檔的文件。
pub fn list_tags(registry: &Registry, scope: &Scope, include_archived: bool) -> TagList {
    let mut tallies: HashMap<String, Tally> = HashMap::new();
    let mut problems = Vec::new();
    for (slot, entry) in registry.select(scope).into_iter().enumerate() {
        match read(registry, entry, include_archived) {
            Ok(rows) => {
                for (document, tag) in rows {
                    count(&mut tallies, (slot, document), &tag);
                }
            }
            Err(error) => problems.push((entry.clone(), Reason::new(error))),
        }
    }
    let mut tags: Vec<(String, Tag)> = tallies
        .into_iter()
        .map(|(key, tally)| {
            let spellings = if tally.exact.is_empty() {
                tally.derived
            } else {
                tally.exact
            };
            let name = spellings
                .into_iter()
                .max_by(|(a, x), (b, y)| x.cmp(y).then_with(|| b.cmp(a)))
                .map_or_else(|| key.clone(), |(name, _)| name);
            let documents = tally.documents.len();
            (key, Tag { name, documents })
        })
        .collect();
    tags.sort_by(|(a, _), (b, _)| a.cmp(b));
    TagList {
        tags: tags.into_iter().map(|(_, tag)| tag).collect(),
        problems,
    }
}

fn count(tallies: &mut HashMap<String, Tally>, document: (usize, i64), tag: &str) {
    let segments: Vec<&str> = tag.split('/').collect();
    for depth in 1..=segments.len() {
        let prefix = segments[..depth].join("/");
        if prefix.is_empty() {
            continue;
        }
        let tally = tallies.entry(tag_key(&prefix)).or_default();
        tally.documents.insert(document);
        let spellings = if depth == segments.len() {
            &mut tally.exact
        } else {
            &mut tally.derived
        };
        *spellings.entry(prefix).or_default() += 1;
    }
}

fn read(
    registry: &Registry,
    entry: &LibraryEntry,
    include_archived: bool,
) -> Result<Vec<(i64, String)>, LibraryError> {
    let reader = FulltextReader::open(&registry.index_file(entry), entry.root())?;
    let mut statement = reader
        .connection()
        .prepare(
            "SELECT t.document, t.tag FROM tags t JOIN documents d ON d.id = t.document \
             WHERE d.archived = 0 OR ?1",
        )
        .map_err(|error| reader.error(error))?;
    statement
        .query_map([include_archived], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| reader.error(error))?
        .collect::<rusqlite::Result<_>>()
        .map_err(|error| reader.error(error))
}
