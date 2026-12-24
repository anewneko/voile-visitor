use std::collections::HashSet;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use voile_core::library::{IndexedDocument, Registry, Scope};
use voile_core::search::{SearchQuery, search};

use crate::books::Book;
use crate::libraries;
use crate::options::Options;

const DEFAULT_LIMIT: usize = 100;
const MAX_LIMIT: usize = 1000;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct CatalogParams {
    #[schemars(description = "只列這個書庫：名稱（資料夾名稱）或根目錄路徑；不填時列全部書庫")]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(
        description = "只列 frontmatter 有這些標籤的文件（全部都要有；不分大小寫，篩選 a 也包含下層標籤 a/b）"
    )]
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    #[schemars(
        description = "只列這個資料夾（相對於書庫根目錄，以 / 分隔）底下的文件，含子資料夾"
    )]
    #[serde(default)]
    pub(crate) folder: Option<String>,
    #[schemars(description = "也列出已歸檔的文件；預設不列出")]
    #[serde(default)]
    pub(crate) include_archived: bool,
    #[schemars(description = "略過前面幾筆，用來分頁；預設 0")]
    #[serde(default)]
    pub(crate) offset: Option<usize>,
    #[schemars(description = "最多回傳幾筆，預設 100，最多 1000")]
    #[serde(default)]
    pub(crate) limit: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Catalog {
    #[schemars(description = "範圍內的書庫")]
    pub(crate) libraries: Vec<LibrarySummary>,
    #[schemars(description = "符合條件的文件總數")]
    pub(crate) total: usize,
    #[schemars(description = "依書庫、路徑排序，從 offset 開始最多 limit 筆")]
    pub(crate) books: Vec<Book>,
    #[schemars(description = "還有更多時，下一頁的 offset")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) next_offset: Option<usize>,
    #[schemars(description = "無法讀取或無法更新索引的書庫與原因")]
    pub(crate) problems: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct LibrarySummary {
    #[schemars(description = "名稱（根目錄的資料夾名稱）")]
    pub(crate) name: String,
    #[schemars(description = "根目錄")]
    pub(crate) root: PathBuf,
    #[schemars(description = "書庫中的文件數")]
    pub(crate) documents: usize,
}

pub(crate) fn catalog(options: &Options, params: &CatalogParams) -> Result<Catalog, String> {
    let registry = libraries::load(options)?;
    let scope = libraries::scope(&registry, params.library.as_deref())?;
    let folder = folder_parts(params.folder.as_deref().unwrap_or_default());
    let mut problems = Vec::new();
    let mut summaries = Vec::new();
    let mut opened = Vec::new();
    for entry in registry.select(&scope) {
        let Some(library) = libraries::open(&registry, entry, &mut problems) else {
            continue;
        };
        match library.documents() {
            Ok(documents) => {
                summaries.push(LibrarySummary {
                    name: entry.name(),
                    root: entry.root().to_path_buf(),
                    documents: documents.len(),
                });
                opened.push((entry, documents));
            }
            Err(error) => problems.push(format!("書庫「{}」：{error}", entry.name())),
        }
    }
    let tagged = tagged(&registry, &scope, &params.tags, params.include_archived);
    let mut books = Vec::new();
    for (entry, documents) in opened {
        books.extend(
            documents
                .into_iter()
                .filter(|document| params.include_archived || !document.archived)
                .filter(|document| in_folder(document, &folder))
                .filter(|document| {
                    tagged
                        .as_ref()
                        .is_none_or(|set| set.contains(&document.path))
                })
                .map(|document| Book::new(entry, document)),
        );
    }
    let total = books.len();
    let offset = params.offset.unwrap_or(0);
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let books: Vec<Book> = books.into_iter().skip(offset).take(limit).collect();
    let shown = offset.saturating_add(books.len());
    Ok(Catalog {
        libraries: summaries,
        total,
        books,
        next_offset: (shown < total).then_some(shown),
        problems,
    })
}

fn tagged(
    registry: &Registry,
    scope: &Scope,
    tags: &[String],
    include_archived: bool,
) -> Option<HashSet<PathBuf>> {
    if tags.is_empty() {
        return None;
    }
    let query = SearchQuery {
        text: String::new(),
        scope: scope.clone(),
        tags: tags.to_vec(),
        include_archived,
    };
    let results = search(registry, &query, usize::MAX);
    Some(
        results
            .hits
            .into_iter()
            .map(|hit| hit.document.path)
            .collect(),
    )
}

fn folder_parts(folder: &str) -> Vec<String> {
    folder
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .map(comparable)
        .collect()
}

fn in_folder(document: &IndexedDocument, folder: &[String]) -> bool {
    let parts: Vec<String> = document.relative.split('/').map(comparable).collect();
    parts.len() > folder.len() && parts.starts_with(folder)
}

fn comparable(part: &str) -> String {
    if cfg!(windows) {
        part.to_lowercase()
    } else {
        part.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{CatalogParams, catalog};
    use crate::fixture::{Fixture, write_under};

    fn relatives(params: &CatalogParams, fixture: &Fixture) -> Vec<String> {
        catalog(fixture.options(), params)
            .unwrap()
            .books
            .into_iter()
            .map(|book| book.relative)
            .collect()
    }

    fn sample(name: &str) -> Fixture {
        let fixture = Fixture::new(name);
        fixture.write("b.md", "---\ntags: [rust, 筆記]\n---\n# 乙\n");
        fixture.write("a.md", "# 甲\n");
        fixture.write("專案/c.md", "---\ntags: [rust]\n---\n");
        fixture.write("專案/子/d.markdown", "丁\n");
        fixture.write("專案二/e.md", "戊\n");
        fixture.write("忽略.txt", "不收\n");
        fixture
    }

    #[test]
    fn lists_every_document_in_path_order() {
        let fixture = sample("catalog");
        let result = catalog(fixture.options(), &CatalogParams::default()).unwrap();
        assert_eq!(result.total, 5);
        assert_eq!(result.libraries.len(), 1);
        assert_eq!(result.libraries[0].name, "books");
        assert_eq!(result.libraries[0].documents, 5);
        assert_eq!(result.next_offset, None);
        let relatives: Vec<&str> = result
            .books
            .iter()
            .map(|book| book.relative.as_str())
            .collect();
        assert_eq!(
            relatives,
            [
                "a.md",
                "b.md",
                "專案/c.md",
                "專案/子/d.markdown",
                "專案二/e.md"
            ]
        );
        assert_eq!(result.books[0].title, "甲");
        assert_eq!(result.books[1].tags, ["rust", "筆記"]);
    }

    #[test]
    fn filters_by_folder_and_tags() {
        let fixture = sample("catalog-filter");
        let folder = CatalogParams {
            folder: Some("專案/".to_owned()),
            ..CatalogParams::default()
        };
        assert_eq!(
            relatives(&folder, &fixture),
            ["專案/c.md", "專案/子/d.markdown"]
        );
        let tags = CatalogParams {
            tags: vec!["rust".to_owned()],
            ..CatalogParams::default()
        };
        assert_eq!(relatives(&tags, &fixture), ["b.md", "專案/c.md"]);
        let both = CatalogParams {
            folder: Some("專案".to_owned()),
            ..tags
        };
        assert_eq!(relatives(&both, &fixture), ["專案/c.md"]);
    }

    #[test]
    fn pages_with_offset_and_limit() {
        let fixture = sample("catalog-page");
        let first = CatalogParams {
            limit: Some(2),
            ..CatalogParams::default()
        };
        let page = catalog(fixture.options(), &first).unwrap();
        assert_eq!(page.books.len(), 2);
        assert_eq!(page.next_offset, Some(2));
        let last = CatalogParams {
            offset: Some(4),
            ..first
        };
        let page = catalog(fixture.options(), &last).unwrap();
        assert_eq!(page.total, 5);
        assert_eq!(page.books.len(), 1);
        assert_eq!(page.next_offset, None);
    }

    #[test]
    fn limits_to_one_library() {
        let mut fixture = sample("catalog-library");
        let other = fixture.add_library("catalog-library-other", "other");
        write_under(other.root(), "x.md", "x\n");
        let all = catalog(fixture.options(), &CatalogParams::default()).unwrap();
        assert_eq!(all.total, 6);
        assert_eq!(all.libraries.len(), 2);
        let one = CatalogParams {
            library: Some("other".to_owned()),
            ..CatalogParams::default()
        };
        let result = catalog(fixture.options(), &one).unwrap();
        assert_eq!(result.total, 1);
        assert_eq!(result.books[0].library, "other");
        assert_eq!(result.libraries.len(), 1);
    }

    #[test]
    fn archived_books_are_listed_only_when_asked() {
        let fixture = Fixture::new("catalog-archived");
        fixture.write("a.md", "---\ntags: [Rust]\n---\n");
        fixture.write("b.md", "---\ntags: [rust/x]\narchived: true\n---\n");
        let plain = CatalogParams::default();
        assert_eq!(relatives(&plain, &fixture), ["a.md"]);
        let tagged = CatalogParams {
            tags: vec!["RUST".to_owned()],
            include_archived: true,
            ..CatalogParams::default()
        };
        assert_eq!(relatives(&tagged, &fixture), ["a.md", "b.md"]);
        let result = catalog(fixture.options(), &tagged).unwrap();
        assert!(result.books[1].archived);
    }

    #[test]
    fn titles_show_markers_as_written() {
        let fixture = Fixture::new("catalog-private");
        fixture.write(
            "a.md",
            "# 主機 >!內網!<
",
        );
        let listed = catalog(fixture.options(), &CatalogParams::default()).unwrap();
        assert_eq!(listed.books[0].title, "主機 >!內網!<");
    }
}
