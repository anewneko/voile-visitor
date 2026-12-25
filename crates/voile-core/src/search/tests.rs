mod archived;
mod concealed;
mod matching;
mod perf;
mod plain;
mod tagging;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{SearchQuery, SearchResults, search, search_concealed};
use crate::library::{Library, LibraryEntry, Registry, Scope};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voile-search-{name}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Shelf {
    books: Vec<TempDir>,
    _config: TempDir,
    registry: Registry,
}

impl Shelf {
    fn new(name: &str, count: usize) -> Self {
        let config = TempDir::new(&format!("{name}-config"));
        let mut registry = Registry::load(config.path()).unwrap();
        let books: Vec<TempDir> = (0..count)
            .map(|index| TempDir::new(&format!("{name}-books{index}")))
            .collect();
        for dir in &books {
            registry.add(dir.path()).unwrap();
        }
        Self {
            books,
            _config: config,
            registry,
        }
    }

    fn entry(&self, index: usize) -> &LibraryEntry {
        &self.registry.entries()[index]
    }

    fn write(&self, index: usize, relative: &str, contents: &str) -> PathBuf {
        let path = self.books[index].path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    fn open(&self, index: usize) -> Library {
        let entry = self.entry(index);
        Library::open(entry, &self.registry.index_file(entry)).unwrap()
    }

    fn scan(&self) {
        for index in 0..self.books.len() {
            self.open(index).scan(|_| {}).unwrap();
        }
    }

    fn search(&self, text: &str) -> SearchResults {
        search(&self.registry, &SearchQuery::new(text), 50)
    }

    fn found(&self, text: &str) -> Vec<String> {
        self.search(text)
            .hits
            .into_iter()
            .map(|hit| hit.document.relative)
            .collect()
    }

    fn found_sorted(&self, text: &str) -> Vec<String> {
        let mut found = self.found(text);
        found.sort();
        found
    }
}

#[test]
fn two_character_chinese_words_are_found() {
    let shelf = Shelf::new("two-chars", 1);
    shelf.write(0, "a.md", "# 筆記\n\n今天整理書庫的索引。\n");
    shelf.write(0, "b.md", "# 其他\n\n沒有相關內容。\n");
    shelf.scan();
    assert_eq!(shelf.found("索引"), ["a.md"]);
    assert_eq!(shelf.found("書"), ["a.md"]);
    assert_eq!(shelf.found("整理書庫"), ["a.md"]);
    assert_eq!(shelf.found("不存在").len(), 0);
}

#[test]
fn every_term_must_appear_and_english_ignores_case() {
    let shelf = Shelf::new("terms", 1);
    shelf.write(0, "a.md", "Rust 的 SQLite 綁定\n");
    shelf.write(0, "b.md", "rust 與 iced\n");
    shelf.scan();
    assert_eq!(shelf.found_sorted("RUST"), ["a.md", "b.md"]);
    assert_eq!(shelf.found("rust sqlite"), ["a.md"]);
    assert_eq!(shelf.found("rust　iced"), ["b.md"]);
}

#[test]
fn quoted_phrases_and_like_wildcards_are_literal() {
    let shelf = Shelf::new("literal", 1);
    shelf.write(0, "a.md", "進度 100% 完成，檔名 a_b.md\n");
    shelf.write(0, "b.md", "進度 100 完成，檔名 axb.md\n");
    shelf.scan();
    assert_eq!(shelf.found("100%"), ["a.md"]);
    assert_eq!(shelf.found("a_b"), ["a.md"]);
    assert_eq!(shelf.found("\"100 完成\""), ["b.md"]);
    assert_eq!(shelf.found("「100% 完成」"), ["a.md"]);
}

#[test]
fn file_names_are_searchable() {
    let shelf = Shelf::new("names", 1);
    shelf.write(0, "旅行/京都計畫.md", "行程內容\n");
    shelf.scan();
    let results = shelf.search("京都");
    assert_eq!(results.total, 1);
    let hit = &results.hits[0];
    assert_eq!(hit.document.relative, "旅行/京都計畫.md");
    assert_eq!(hit.matches, 0);
    assert_eq!(hit.first, None);
    assert_eq!(hit.snippet.text, "行程內容");
}

#[test]
fn hits_report_position_section_snippet_and_tags() {
    let shelf = Shelf::new("details", 1);
    let source =
        "---\ntags: [旅行, 筆記]\n---\n# 京都\n\n## 交通\n\n搭乘新幹線到京都車站，再轉搭巴士。\n";
    shelf.write(0, "a.md", source);
    shelf.scan();
    let results = shelf.search("巴士");
    let hit = &results.hits[0];
    let first = hit.first.unwrap();
    assert_eq!(&source[first.to_range()], "巴士");
    assert_eq!(hit.section, ["京都", "交通"]);
    assert_eq!(hit.matches, 1);
    assert_eq!(hit.document.tags, ["旅行", "筆記"]);
    assert_eq!(hit.document.display_title(), "京都");
    assert_eq!(hit.library, *shelf.entry(0));
    assert_eq!(hit.snippet.text, "搭乘新幹線到京都車站，再轉搭巴士。");
    let mark = hit.snippet.marks[0].clone();
    assert_eq!(&hit.snippet.text[mark], "巴士");
}

#[test]
fn results_are_ranked_by_title_name_and_frequency() {
    let shelf = Shelf::new("rank", 1);
    shelf.write(0, "once.md", "這裡提到索引一次。\n");
    shelf.write(0, "many.md", "索引、索引、索引。\n");
    shelf.write(0, "title.md", "# 索引設計\n\n內容。\n");
    shelf.scan();
    assert_eq!(shelf.found("索引"), ["title.md", "many.md", "once.md"]);
}

#[test]
fn all_libraries_are_searched_unless_one_is_chosen() {
    let shelf = Shelf::new("scope", 2);
    shelf.write(0, "a.md", "共同的詞\n");
    shelf.write(1, "b.md", "共同的詞\n");
    shelf.scan();
    let all = shelf.search("共同");
    assert_eq!(all.total, 2);
    let libraries: Vec<&LibraryEntry> = all.hits.iter().map(|hit| &hit.library).collect();
    assert!(libraries.contains(&shelf.entry(0)) && libraries.contains(&shelf.entry(1)));
    let query = SearchQuery {
        scope: Scope::One(shelf.entry(1).id().clone()),
        ..SearchQuery::new("共同")
    };
    let one = search(&shelf.registry, &query, 50);
    assert_eq!(one.total, 1);
    assert_eq!(one.hits[0].library, *shelf.entry(1));
}

#[test]
fn tags_filter_and_list_documents_without_text() {
    let shelf = Shelf::new("tags", 1);
    shelf.write(0, "a.md", "---\ntags: [rust, 筆記]\n---\n內容甲\n");
    shelf.write(0, "b.md", "---\ntags: [rust]\n---\n內容乙\n");
    shelf.write(0, "c.md", "內容丙\n");
    shelf.scan();
    let query = |text: &str, tags: &[&str]| SearchQuery {
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        ..SearchQuery::new(text)
    };
    let found = |query: SearchQuery| -> Vec<String> {
        let mut found: Vec<String> = search(&shelf.registry, &query, 50)
            .hits
            .into_iter()
            .map(|hit| hit.document.relative)
            .collect();
        found.sort();
        found
    };
    assert_eq!(found(query("內容", &["rust"])), ["a.md", "b.md"]);
    assert_eq!(found(query("", &["rust", "筆記"])), ["a.md"]);
    assert_eq!(found(query("", &["Rust"])), ["a.md", "b.md"]);
    let listed = search(&shelf.registry, &query("", &["rust"]), 50);
    assert_eq!(listed.hits[0].snippet.text, "內容甲");
    assert_eq!(found(query("", &[])).len(), 0);
}

#[test]
fn the_index_follows_changes_and_removals() {
    let shelf = Shelf::new("sync", 1);
    let path = shelf.write(0, "a.md", "舊的內容\n");
    let mut library = shelf.open(0);
    library.scan(|_| {}).unwrap();
    assert_eq!(shelf.found("舊的"), ["a.md"]);
    fs::write(&path, "新的內容，多寫幾個字讓大小不同\n").unwrap();
    library.apply(std::slice::from_ref(&path)).unwrap();
    assert_eq!(shelf.found("舊的").len(), 0);
    assert_eq!(shelf.found("新的"), ["a.md"]);
    fs::remove_file(&path).unwrap();
    library.apply(std::slice::from_ref(&path)).unwrap();
    assert_eq!(shelf.found("新的").len(), 0);
    shelf.write(0, "b.md", "重建後\n");
    library.rebuild(|_| {}).unwrap();
    assert_eq!(shelf.found("重建"), ["b.md"]);
    library.clear().unwrap();
    assert_eq!(shelf.found("重建").len(), 0);
}

#[test]
fn unreadable_libraries_are_reported_and_others_still_answer() {
    let shelf = Shelf::new("problems", 2);
    shelf.write(0, "a.md", "可以找到\n");
    shelf.open(0).scan(|_| {}).unwrap();
    let results = shelf.search("找到");
    assert_eq!(results.total, 1);
    assert_eq!(results.problems.len(), 1);
    assert_eq!(results.problems[0].0, *shelf.entry(1));
    assert!(results.problems[0].1.to_string().contains("尚未建立"));
}

#[test]
fn query_syntax_characters_are_literal() {
    let shelf = Shelf::new("syntax", 1);
    shelf.write(0, "a.md", "他說 \"hello\" 然後 NOT* 與 col:val\n");
    shelf.write(0, "b.md", "他說 hello 然後 NOT 與 col val\n");
    shelf.scan();
    assert_eq!(shelf.found("「\"hello\"」"), ["a.md"]);
    assert_eq!(shelf.found("NOT*"), ["a.md"]);
    assert_eq!(shelf.found("col:val"), ["a.md"]);
    assert_eq!(shelf.found_sorted("hello"), ["a.md", "b.md"]);
}

#[test]
fn large_libraries_are_searched_in_parallel_with_the_same_results() {
    let shelf = Shelf::new("parallel", 1);
    for index in 0..1300 {
        let body = if index % 3 == 0 {
            format!("# 第 {index} 份\n\n共同的詞與索引\n")
        } else {
            format!("# 第 {index} 份\n\n共同的詞\n")
        };
        shelf.write(0, &format!("d{}/n{index:04}.md", index % 7), &body);
    }
    shelf.scan();
    assert_eq!(shelf.search("共同").total, 1300);
    assert_eq!(shelf.search("詞與索引").total, 434);
    let found = shelf.search("索引");
    assert_eq!(found.total, 434);
    assert_eq!(found.hits.len(), 50);
    assert!(found.hits.iter().all(|hit| hit.matches == 1));
    assert_eq!(found.problems, []);
}
