use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use voile_core::document::Document;

use super::source::{Candidate, list_folder, match_sections, read_sections, sections_of, within};

struct Shelf(PathBuf);

impl Shelf {
    fn new(files: &[&str]) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "voile-completion-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "# 標題\n").unwrap();
        }
        Self(root)
    }

    fn list(&self, head: &str, stem: &str) -> Vec<String> {
        inserts(&list_folder(head, stem, '\\', &self.0).unwrap())
    }
}

impl Drop for Shelf {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn inserts(candidates: &[Candidate]) -> Vec<String> {
    candidates
        .iter()
        .map(|candidate| candidate.insert.clone())
        .collect()
}

#[test]
fn folders_come_first_and_only_markdown_files_are_listed() {
    let shelf = Shelf::new(&[
        "b.md",
        "A.markdown",
        "c.txt",
        "d.mdown",
        "圖.png",
        "zoo/x.md",
        "Docs/x.md",
        "node_modules/x.md",
    ]);
    assert_eq!(
        shelf.list("", ""),
        [r"Docs\", r"node_modules\", r"zoo\", "A.markdown", "b.md"]
    );
}

#[test]
fn names_match_by_prefix_regardless_of_case() {
    let shelf = Shelf::new(&["Notes.md", "notebook/x.md", "my notes.md", "筆記 一.md"]);
    assert_eq!(shelf.list("", "NOTE"), [r"notebook\", "Notes.md"]);
    assert_eq!(shelf.list("", "my n"), ["my notes.md"]);
    assert_eq!(shelf.list("", "筆"), ["筆記 一.md"]);
    assert_eq!(shelf.list("", "notes.mdx"), [""; 0]);
}

#[test]
fn dotted_names_are_listed_only_when_asked_for() {
    let shelf = Shelf::new(&[".git/x.md", ".note.md", "a.md"]);
    assert_eq!(shelf.list("", ""), ["a.md"]);
    assert_eq!(shelf.list("", "."), [r".git\", ".note.md"]);
    assert_eq!(shelf.list("", ".g"), [r".git\"]);
}

#[cfg(windows)]
#[test]
fn hidden_items_are_not_listed() {
    let shelf = Shelf::new(&["secret/x.md", "a.md"]);
    let status = std::process::Command::new("attrib")
        .arg("+h")
        .arg(shelf.0.join("secret"))
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(shelf.list("", ""), ["a.md"]);
}

#[test]
fn relative_absolute_and_parent_folders_are_read() {
    let shelf = Shelf::new(&["我的 書/內頁/a b.md", "我的 書/c.md"]);
    let inner = shelf.0.join("我的 書").join("內頁");
    let read = |head: &str| inserts(&list_folder(head, "", '\\', &inner).unwrap());
    assert_eq!(read(""), ["a b.md"]);
    assert_eq!(read(r"..\"), [r"內頁\", "c.md"]);
    assert_eq!(read("../"), [r"內頁\", "c.md"]);
    assert_eq!(read(r"..\..\我的 書/"), [r"內頁\", "c.md"]);
    let absolute = format!(r"{}\我的 書\", shelf.0.display());
    assert_eq!(read(&absolute), [r"內頁\", "c.md"]);
}

#[test]
fn hashes_in_names_are_escaped_so_that_enter_opens_the_file() {
    let shelf = Shelf::new(&["C#.md", "a%20b.md"]);
    assert_eq!(shelf.list("", "c"), ["C%23.md"]);
    assert_eq!(shelf.list("", "C%23"), ["C%23.md"]);
    assert_eq!(shelf.list("", "a"), ["a%2520b.md"]);
    assert!(shelf.0.join("C#.md").is_file());
}

#[test]
fn unreadable_folders_explain_why_and_urls_have_no_candidates() {
    let shelf = Shelf::new(&["a.md"]);
    let error = list_folder(r"沒有\", "", '\\', &shelf.0).unwrap_err();
    assert!(
        error.to_string().starts_with("找不到這個資料夾："),
        "{error}"
    );
    assert!(list_folder(r"a.md\", "", '\\', &shelf.0).is_err());
    assert_eq!(shelf.list("https://example.com/", ""), [""; 0]);
}

#[test]
fn sections_match_by_text_or_anchor_and_keep_their_level() {
    let document = Document::new("# Read Me\n\n## 安裝 步驟\n\n### Read Me\n\n## !!!\n");
    let found = |stem: &str| match_sections(sections_of(&document), stem);
    assert_eq!(inserts(&found("")), ["read-me", "安裝-步驟", "read-me-1"]);
    assert_eq!(inserts(&found("read m")), ["read-me", "read-me-1"]);
    assert_eq!(inserts(&found("READ-ME-")), ["read-me-1"]);
    let depths: Vec<u8> = found("").iter().map(|candidate| candidate.depth).collect();
    assert_eq!(depths, [0, 1, 2]);
    assert_eq!(found("安裝")[0].label, "安裝 步驟");
}

#[test]
fn sections_of_a_closed_document_are_read_from_the_file() {
    let shelf = Shelf::new(&["a.md"]);
    let sections = read_sections("a.md", &shelf.0, None).unwrap();
    assert_eq!(sections[0].anchor, "標題");
    let error = read_sections("b.md", &shelf.0, None).unwrap_err();
    assert!(error.to_string().starts_with("找不到這份文件："), "{error}");
    assert!(read_sections("https://a.b/c", Path::new("."), None).is_ok_and(|all| all.is_empty()));
}

#[test]
fn slow_reads_give_up_after_the_limit() {
    let slow = within(Duration::from_millis(20), || {
        thread::sleep(Duration::from_secs(2));
        Ok(())
    });
    assert!(slow.unwrap_err().to_string().contains("沒有回應"));
    assert_eq!(within(Duration::from_secs(5), || Ok(7)), Ok(7));
}
