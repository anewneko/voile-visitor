//! 全文檢索：在書庫索引中找出包含查詢詞的文件，排序並產生結果片段。
//!
//! 全文索引是書庫索引（[`crate::library`]）裡的 SQLite FTS5 表（trigram 分詞），隨掃描與檔案監看
//! 在同一個交易中更新。3 個字以上的詞先用索引找出含有它每個三字片段的文件，再在原文中確認；
//! 1、2 個字的詞（例如兩字中文詞）直接比對原文。文件多時分成幾段、用多個執行緒同時比對，
//! 5000 份文件、每份都符合的最壞情況仍在 50 毫秒左右。英文不分大小寫（只限 ASCII）。
//!
//! 索引的是 Markdown 原始文字，所以命中位置（[`SearchHit::first`]）就是原文的位元組偏移，
//! 開啟文件後可以直接對應到區塊。

mod find;
mod gather;
mod query;
mod rank;
mod snippet;
mod visible;

#[cfg(test)]
mod tests;

use gather::{Source, gather};

use crate::document::{Document, SourceRange};
use crate::language::Reason;
use crate::library::{Filter, FulltextReader, IndexedDocument, LibraryEntry, Registry};

pub use find::find_terms;
pub use query::{SearchQuery, terms};
pub use snippet::Snippet;

/// 一筆檢索結果。
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    /// 文件所屬的書庫。
    pub library: LibraryEntry,
    /// 文件（含標籤）。
    pub document: IndexedDocument,
    /// 查詢詞在本文中出現的總次數（只在路徑命中、或只用標籤篩選時為 0）。
    pub matches: usize,
    /// 本文中第一個命中的範圍（索引當時的原文位元組偏移）；本文沒有命中時為 `None`。
    pub first: Option<SourceRange>,
    /// 第一個命中處所在的章節：由外到內的標題文字。不在任何標題下時為空。
    pub section: Vec<String>,
    /// 第一個命中處附近的片段（見 [`Snippet`]）；本文沒有命中時是文件開頭。
    pub snippet: Snippet,
    /// 排序分數，越大越前面。
    pub score: f64,
}

/// 檢索的結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchResults {
    /// 依分數排序的結果，最多 `limit` 筆。
    pub hits: Vec<SearchHit>,
    /// 符合條件的文件總數（可能多於 `hits`）。
    pub total: usize,
    /// 無法搜尋的書庫與原因（例如索引尚未建立），其他書庫的結果照常回傳。
    pub problems: Vec<(LibraryEntry, Reason)>,
}

/// 在 `registry` 中 `query.scope` 範圍內的書庫搜尋，回傳分數最高的 `limit` 筆。
///
/// 每次呼叫各自開啟索引的唯讀連線，用完即關，不會妨礙書庫的掃描或移除。
/// 沒有任何條件時回傳空的結果。
pub fn search(registry: &Registry, query: &SearchQuery, limit: usize) -> SearchResults {
    run(registry, query, limit, false)
}

/// 和 [`search`] 一樣，但防窺（[`crate::privacy`]）的內容不參與比對：先把每份文件的防窺內容換成
/// [`crate::privacy::REDACTED`] 再比對、排序、產生片段與章節；標題不能使用防窺，照原文比對。
/// 給 MCP 使用，無法用「搜某個詞有沒有結果」反推出防窺內容。結果的 [`SearchHit::first`] 是遮蔽後文字的位置。
pub fn search_concealed(registry: &Registry, query: &SearchQuery, limit: usize) -> SearchResults {
    run(registry, query, limit, true)
}

fn run(registry: &Registry, query: &SearchQuery, limit: usize, conceal: bool) -> SearchResults {
    let terms = query.terms();
    let mut results = SearchResults::default();
    if terms.is_empty() && query.tags.is_empty() {
        return results;
    }
    let filter = Filter {
        terms: &terms,
        tags: &query.tags,
        include_archived: query.include_archived,
        conceal,
    };
    let mut readers = Vec::new();
    let mut scored = Vec::new();
    for entry in registry.select(&query.scope) {
        let file = registry.index_file(entry);
        let found = FulltextReader::open(&file, entry.root()).and_then(|reader| {
            let source = Source {
                reader: &reader,
                file: &file,
                root: entry.root(),
            };
            Ok((gather(&source, &filter)?, reader))
        });
        match found {
            Ok((found, reader)) => {
                let slot = readers.len();
                scored.extend(found.into_iter().map(|scored| (slot, scored)));
                readers.push((entry.clone(), reader));
            }
            Err(error) => results.problems.push((entry.clone(), Reason::new(error))),
        }
    }
    results.total = scored.len();
    scored.sort_by(|(_, a), (_, b)| {
        b.score.total_cmp(&a.score).then_with(|| {
            a.candidate
                .document
                .relative
                .cmp(&b.candidate.document.relative)
        })
    });
    scored.truncate(limit);
    for (slot, scored) in scored {
        let (entry, reader) = &readers[slot];
        let mut hit = finish(entry, scored, &terms, conceal);
        match reader.tags(hit.1) {
            Ok(tags) => hit.0.document.tags = tags,
            Err(error) => results.problems.push((entry.clone(), Reason::new(error))),
        }
        results.hits.push(hit.0);
    }
    results
}

fn finish(
    entry: &LibraryEntry,
    scored: rank::Scored,
    terms: &[String],
    conceal: bool,
) -> (SearchHit, i64) {
    let rank::Scored {
        candidate,
        score,
        matches,
        first,
    } = scored;
    let document = Document::new(candidate.body);
    let at = first.map_or_else(|| snippet::first_content(&document), |range| range.start);
    let section = if first.is_some() {
        snippet::section(&document, at)
    } else {
        Vec::new()
    };
    let snippet = if conceal {
        Snippet::around(document.source(), at, terms)
    } else {
        Snippet::plain(document.source(), at, first, terms)
    };
    let hit = SearchHit {
        library: entry.clone(),
        document: candidate.document,
        matches,
        first,
        section,
        snippet,
        score,
    };
    (hit, candidate.id)
}
