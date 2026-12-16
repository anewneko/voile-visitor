use std::fs;

use super::{Fixture, relatives};
use crate::library::{LibraryError, Progress, ScanReport};

fn report(added: usize, updated: usize, removed: usize) -> ScanReport {
    ScanReport {
        added,
        updated,
        removed,
    }
}

#[test]
fn scanning_indexes_markdown_and_skips_the_rest() {
    let fixture = Fixture::new("scan-basic");
    let books = &fixture.books;
    books.write("a.md", "---\ntags: [x, y]\n---\n# 甲\n");
    books.write("sub/b.markdown", "# 乙\n");
    books.write("sub/deeper/C.MD", "無標題\n");
    books.write("notes.txt", "# 不是 md\n");
    books.write(".git/d.md", "# 隱藏\n");
    books.write(".obsidian/e.md", "# 隱藏\n");
    books.write("node_modules/pkg/README.md", "# 套件\n");
    books.write("sub/.hidden.md", "# 隱藏檔\n");
    let mut library = fixture.open();
    let mut seen = Vec::new();
    let result = library.scan(|progress| seen.push(progress)).unwrap();
    assert_eq!(result, report(3, 0, 0));
    assert_eq!(seen.last(), Some(&Progress { done: 3, total: 3 }));
    assert_eq!(
        relatives(&library),
        ["a.md", "sub/b.markdown", "sub/deeper/C.MD"]
    );
    let documents = library.documents().unwrap();
    assert_eq!(documents[0].title.as_deref(), Some("甲"));
    assert_eq!(documents[0].tags, ["x", "y"]);
    assert_eq!(documents[0].path, books.path().join("a.md"));
    assert_eq!(documents[2].title, None);
    assert_eq!(documents[2].display_title(), "C");
    assert_eq!(library.count().unwrap(), 3);
}

#[test]
fn scanning_never_changes_the_files() {
    let fixture = Fixture::new("scan-readonly");
    let path = fixture.books.write("a.md", "\u{feff}# 甲\r\n\r\n內容");
    let before = fs::read(&path).unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    fixture.scanned();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    assert_eq!(fs::read_dir(fixture.books.path()).unwrap().count(), 1);
}

#[test]
fn unchanged_files_are_not_read_again() {
    let fixture = Fixture::new("scan-again");
    fixture.books.write("a.md", "# 甲\n");
    fixture.books.write("b.md", "# 乙\n");
    fixture.scanned();
    let mut library = fixture.open();
    assert!(!library.was_rebuilt());
    let mut seen = Vec::new();
    assert!(
        library
            .scan(|progress| seen.push(progress))
            .unwrap()
            .is_empty()
    );
    assert_eq!(seen, [Progress { done: 0, total: 0 }]);
    fixture.books.write("b.md", "# 乙改過了\n");
    fixture.books.write("c.md", "# 丙\n");
    fs::remove_file(fixture.books.path().join("a.md")).unwrap();
    assert_eq!(library.scan(|_| {}).unwrap(), report(1, 1, 1));
    assert_eq!(relatives(&library), ["b.md", "c.md"]);
    let b = library
        .document(&fixture.books.path().join("b.md"))
        .unwrap()
        .unwrap();
    assert_eq!(b.title.as_deref(), Some("乙改過了"));
}

#[test]
fn rebuilding_reads_every_file() {
    let fixture = Fixture::new("scan-rebuild");
    fixture.books.write("a.md", "# 甲\n");
    let mut library = fixture.scanned();
    assert_eq!(library.rebuild(|_| {}).unwrap(), report(0, 1, 0));
    library.clear().unwrap();
    assert_eq!(library.count().unwrap(), 0);
    assert_eq!(library.scan(|_| {}).unwrap(), report(1, 0, 0));
}

#[test]
fn invalid_utf8_files_are_listed_with_a_reason() {
    let fixture = Fixture::new("scan-binary");
    fs::write(
        fixture.books.path().join("bad.md"),
        [0xff, 0xfe, 0x00, 0x80],
    )
    .unwrap();
    let library = fixture.scanned();
    let documents = library.documents().unwrap();
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0].problem.as_deref(), Some("不是 UTF-8 文字"));
}

#[test]
fn applying_changes_updates_single_files() {
    let fixture = Fixture::new("apply-files");
    let a = fixture.books.write("a.md", "# 甲\n");
    let mut library = fixture.scanned();
    let b = fixture.books.write("b.md", "---\ntags: [新]\n---\n");
    fixture.books.write("a.md", "# 甲二\n");
    let text = fixture.books.write("x.txt", "不收");
    assert_eq!(
        library.apply(&[a.clone(), b.clone(), text]).unwrap(),
        report(1, 1, 0)
    );
    assert_eq!(library.document(&b).unwrap().unwrap().tags, ["新"]);
    assert!(library.apply(std::slice::from_ref(&a)).unwrap().is_empty());
    fs::remove_file(&a).unwrap();
    assert_eq!(library.apply(&[a]).unwrap(), report(0, 0, 1));
    assert_eq!(relatives(&library), ["b.md"]);
}

#[test]
fn renaming_a_file_moves_it_in_the_index() {
    let fixture = Fixture::new("apply-rename");
    let old = fixture.books.write("old.md", "# 甲\n");
    let mut library = fixture.scanned();
    let new = fixture.books.path().join("new.md");
    fs::rename(&old, &new).unwrap();
    assert_eq!(library.apply(&[old, new]).unwrap(), report(1, 0, 1));
    assert_eq!(relatives(&library), ["new.md"]);
}

#[test]
fn folder_events_rescan_the_whole_folder() {
    let fixture = Fixture::new("apply-folder");
    fixture.books.write("dir/a.md", "# 甲\n");
    fixture.books.write("dir/sub/b.md", "# 乙\n");
    fixture.books.write("other/c.md", "# 丙\n");
    let mut library = fixture.scanned();
    let old = fixture.books.path().join("dir");
    let new = fixture.books.path().join("moved");
    fs::rename(&old, &new).unwrap();
    assert_eq!(library.apply(&[old, new.clone()]).unwrap(), report(2, 0, 2));
    assert_eq!(
        relatives(&library),
        ["moved/a.md", "moved/sub/b.md", "other/c.md"]
    );
    fs::remove_dir_all(&new).unwrap();
    assert_eq!(library.apply(&[new]).unwrap(), report(0, 0, 2));
    assert_eq!(relatives(&library), ["other/c.md"]);
}

#[test]
fn a_root_event_rescans_everything() {
    let fixture = Fixture::new("apply-root");
    let mut library = fixture.scanned();
    fixture.books.write("a.md", "# 甲\n");
    fixture.books.write("x/b.md", "# 乙\n");
    let root = fixture.books.path().to_path_buf();
    assert_eq!(library.apply(&[root]).unwrap(), report(2, 0, 0));
}

#[test]
fn events_outside_or_in_skipped_folders_are_ignored() {
    let fixture = Fixture::new("apply-ignored");
    let mut library = fixture.scanned();
    let hidden = fixture.books.write(".git/a.md", "# 甲\n");
    let modules = fixture.books.write("node_modules/b.md", "# 乙\n");
    let outside = fixture.config.write("c.md", "# 丙\n");
    let folder = fixture.books.path().join("node_modules");
    assert!(
        library
            .apply(&[hidden, modules, outside, folder])
            .unwrap()
            .is_empty()
    );
    assert_eq!(library.count().unwrap(), 0);
}

#[cfg(windows)]
#[test]
fn renaming_only_the_case_keeps_one_entry() {
    let fixture = Fixture::new("apply-case");
    let old = fixture.books.write("note.md", "# 甲\n");
    let mut library = fixture.scanned();
    let new = fixture.books.path().join("Note.md");
    fs::rename(&old, &new).unwrap();
    library.apply(&[old, new]).unwrap();
    library.scan(|_| {}).unwrap();
    assert_eq!(library.count().unwrap(), 1);
}

#[test]
fn an_unavailable_root_keeps_the_old_index() {
    let fixture = Fixture::new("scan-unavailable");
    fixture.books.write("a.md", "# 甲\n");
    let mut library = fixture.scanned();
    let moved = fixture.books.path().with_extension("away");
    fs::rename(fixture.books.path(), &moved).unwrap();
    let scan = library.scan(|_| {});
    let applied = library.apply(&[fixture.books.path().join("a.md")]);
    fs::rename(&moved, fixture.books.path()).unwrap();
    assert!(matches!(scan, Err(LibraryError::Unavailable { .. })));
    assert!(matches!(applied, Err(LibraryError::Unavailable { .. })));
    assert_eq!(relatives(&library), ["a.md"]);
    assert!(library.scan(|_| {}).unwrap().is_empty());
}

#[test]
fn tags_edited_outside_the_app_reach_the_index() {
    let fixture = Fixture::new("apply-tags");
    let path = fixture.books.write("a.md", "---\ntags: [舊]\n---\n# 甲\n");
    let mut library = fixture.scanned();
    let tags = |library: &crate::library::Library| library.document(&path).unwrap().unwrap().tags;
    assert_eq!(tags(&library), ["舊"]);
    fs::write(&path, "---\ntags:\n  - 新\n  - 另一個\n---\n# 甲\n").unwrap();
    library.apply(std::slice::from_ref(&path)).unwrap();
    assert_eq!(tags(&library), ["新", "另一個"]);
    fs::write(&path, "# 甲，拿掉 frontmatter\n").unwrap();
    library.scan(|_| {}).unwrap();
    assert_eq!(tags(&library), Vec::<String>::new());
    assert!(!library.document(&path).unwrap().unwrap().archived);
}

#[test]
fn archived_documents_are_counted_separately() {
    let fixture = Fixture::new("archived-count");
    fixture
        .books
        .write("a.md", "---\narchived: true\n---\n# 甲\n");
    let b = fixture.books.write("b.md", "# 乙\n");
    fixture
        .books
        .write("c.md", "---\narchived: false\n---\n# 丙\n");
    let mut library = fixture.scanned();
    assert_eq!(
        (library.count().unwrap(), library.archived_count().unwrap()),
        (3, 1)
    );
    fs::write(&b, "---\narchived: true\n---\n# 乙\n").unwrap();
    library.apply(std::slice::from_ref(&b)).unwrap();
    assert_eq!(library.archived_count().unwrap(), 2);
}
