use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use voile_core::search::{SearchHit, SearchQuery, search_concealed};

use crate::books::Book;
use crate::libraries;
use crate::options::Options;

const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 200;

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub(crate) struct SeekParams {
    #[schemars(
        description = "要找的詞，以空白分隔，文件要包含全部的詞；用 \"…\" 或 「…」 包住的是一個詞（可含空白）。英文不分大小寫。只用標籤篩選時可以留空"
    )]
    #[serde(default)]
    pub(crate) query: String,
    #[schemars(description = "只找這個書庫：名稱（資料夾名稱）或根目錄路徑；不填時找全部書庫")]
    #[serde(default)]
    pub(crate) library: Option<String>,
    #[schemars(
        description = "文件的 frontmatter 必須有這些標籤（全部都要有；不分大小寫，篩選 a 也包含下層標籤 a/b）"
    )]
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    #[schemars(description = "也找已歸檔的文件；預設不找")]
    #[serde(default)]
    pub(crate) include_archived: bool,
    #[schemars(description = "最多回傳幾筆，預設 20，最多 200")]
    #[serde(default)]
    pub(crate) limit: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SeekResults {
    #[schemars(description = "符合條件的文件總數（可能多於 hits）")]
    pub(crate) total: usize,
    #[schemars(description = "依相關度排序的結果")]
    pub(crate) hits: Vec<SeekHit>,
    #[schemars(description = "無法搜尋或無法更新索引的書庫與原因；其他書庫的結果照常回傳")]
    pub(crate) problems: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SeekHit {
    #[serde(flatten)]
    pub(crate) book: Book,
    #[schemars(description = "查詢詞在本文中出現的次數")]
    pub(crate) matches: usize,
    #[schemars(description = "第一個命中處所在的章節，由外到內的標題文字")]
    pub(crate) section: Vec<String>,
    #[schemars(description = "第一個命中處附近的一段原文（換行合成空白；防窺的內容已遮蔽）")]
    pub(crate) snippet: String,
}

impl SeekHit {
    fn new(hit: SearchHit) -> Self {
        Self {
            book: Book::new(&hit.library, hit.document),
            matches: hit.matches,
            section: hit.section,
            snippet: hit.snippet.text,
        }
    }
}

pub(crate) fn seek(options: &Options, params: &SeekParams) -> Result<SeekResults, String> {
    let registry = libraries::load(options)?;
    let query = SearchQuery {
        text: params.query.clone(),
        scope: libraries::scope(&registry, params.library.as_deref())?,
        tags: params.tags.clone(),
        include_archived: params.include_archived,
    };
    if query.is_empty() {
        return Err("請給要找的詞（query）或標籤（tags）".to_owned());
    }
    let mut problems = Vec::new();
    libraries::refresh(&registry, &query.scope, &mut problems);
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let results = search_concealed(&registry, &query, limit);
    for (entry, reason) in &results.problems {
        let problem = format!("書庫「{}」：{reason}", entry.name());
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    Ok(SeekResults {
        total: results.total,
        hits: results.hits.into_iter().map(SeekHit::new).collect(),
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::{SeekParams, seek};
    use crate::fixture::{Fixture, write_under};

    fn params(query: &str) -> SeekParams {
        SeekParams {
            query: query.to_owned(),
            ..SeekParams::default()
        }
    }

    #[test]
    fn finds_documents_containing_every_term() {
        let fixture = Fixture::new("seek");
        let both = fixture.write(
            "筆記/雙詞.md",
            "# 圖書館\n\n## 規則\n\n魔法與書庫都在這裡。\n",
        );
        fixture.write("單詞.md", "只有魔法。\n");
        let results = seek(fixture.options(), &params("魔法 書庫")).unwrap();
        assert_eq!(results.total, 1);
        let hit = &results.hits[0];
        assert_eq!(hit.book.path, both);
        assert_eq!(hit.book.relative, "筆記/雙詞.md");
        assert_eq!(hit.book.library, "books");
        assert_eq!(hit.book.title, "圖書館");
        assert_eq!(hit.section, ["圖書館", "規則"]);
        assert!(hit.snippet.contains("魔法與書庫"));
        assert_eq!(results.problems, Vec::<String>::new());
    }

    #[test]
    fn sees_files_written_since_the_last_call() {
        let fixture = Fixture::new("seek-fresh");
        fixture.write("a.md", "第一份\n");
        assert_eq!(seek(fixture.options(), &params("第二份")).unwrap().total, 0);
        fixture.write("b.md", "第二份\n");
        assert_eq!(seek(fixture.options(), &params("第二份")).unwrap().total, 1);
    }

    #[test]
    fn filters_by_tags_and_library() {
        let mut fixture = Fixture::new("seek-filter");
        fixture.write("a.md", "---\ntags: [rust]\n---\n共同的詞\n");
        fixture.write("b.md", "共同的詞\n");
        let other = fixture.add_library("seek-filter-other", "other");
        write_under(other.root(), "c.md", "---\ntags: [rust]\n---\n共同的詞\n");
        assert_eq!(
            seek(fixture.options(), &params("共同的詞")).unwrap().total,
            3
        );
        let tagged = SeekParams {
            tags: vec!["rust".to_owned()],
            ..params("共同的詞")
        };
        assert_eq!(seek(fixture.options(), &tagged).unwrap().total, 2);
        let only_tags = SeekParams {
            tags: vec!["rust".to_owned()],
            ..params("")
        };
        assert_eq!(seek(fixture.options(), &only_tags).unwrap().total, 2);
        let one = SeekParams {
            library: Some("other".to_owned()),
            ..params("共同的詞")
        };
        let results = seek(fixture.options(), &one).unwrap();
        assert_eq!(results.total, 1);
        assert_eq!(results.hits[0].book.library, "other");
    }

    #[test]
    fn limit_caps_the_hits_but_not_the_total() {
        let fixture = Fixture::new("seek-limit");
        for index in 0..5 {
            fixture.write(&format!("{index}.md"), "重複的詞\n");
        }
        let limited = SeekParams {
            limit: Some(2),
            ..params("重複的詞")
        };
        let results = seek(fixture.options(), &limited).unwrap();
        assert_eq!(results.total, 5);
        assert_eq!(results.hits.len(), 2);
    }

    #[test]
    fn an_empty_query_is_refused() {
        let fixture = Fixture::new("seek-empty");
        assert!(seek(fixture.options(), &params("  ")).is_err());
        let missing = SeekParams {
            library: Some("沒有這個".to_owned()),
            ..params("詞")
        };
        assert!(
            seek(fixture.options(), &missing)
                .unwrap_err()
                .contains("沒有這個")
        );
    }

    #[test]
    fn an_unreachable_library_is_reported_while_others_answer() {
        let mut fixture = Fixture::new("seek-gone");
        fixture.write("a.md", "在這裡\n");
        let other = fixture.add_library("seek-gone-other", "other");
        std::fs::remove_dir_all(other.root()).unwrap();
        let results = seek(fixture.options(), &params("在這裡")).unwrap();
        assert_eq!(results.total, 1);
        assert!(
            results
                .problems
                .iter()
                .any(|problem| problem.contains("other"))
        );
    }

    #[test]
    fn the_books_root_is_used_as_the_library() {
        let fixture = Fixture::new("seek-root");
        fixture.write("x.md", "內容\n");
        let by_root = SeekParams {
            library: Some(fixture.books().display().to_string()),
            ..params("內容")
        };
        assert_eq!(seek(fixture.options(), &by_root).unwrap().total, 1);
    }

    #[test]
    fn private_content_is_neither_matched_nor_shown() {
        let fixture = Fixture::new("seek-private");
        fixture.write(
            "帳密.md",
            "# 主機 >!內網!<

帳號：admin 密碼：>!hunter2!<

```
token: >!t0ken!<
```
",
        );
        assert_eq!(
            seek(fixture.options(), &params("hunter2")).unwrap().total,
            0
        );
        assert_eq!(seek(fixture.options(), &params("內網")).unwrap().total, 1);
        assert_eq!(seek(fixture.options(), &params("t0ken")).unwrap().total, 0);
        let code = seek(fixture.options(), &params("token")).unwrap();
        assert!(code.hits[0].snippet.contains("token: >!（已遮蔽）!<"));
        let results = seek(fixture.options(), &params("admin")).unwrap();
        let hit = &results.hits[0];
        assert_eq!(hit.book.title, "主機 >!內網!<");
        assert_eq!(hit.section, ["主機 >!內網!<"]);
        assert!(hit.snippet.contains("密碼：>!（已遮蔽）!<"));
        assert!(!hit.snippet.contains("hunter2"));
    }
}
