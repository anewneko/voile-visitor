use std::path::PathBuf;

use super::Fixture;
use crate::library::{
    LibraryError, OutlineDocument, OutlineHeading, OutlineMatch, filter_outline, outline,
};

fn heading(level: u8, text: &str, parent: Option<usize>) -> OutlineHeading {
    OutlineHeading {
        level,
        text: text.to_owned(),
        anchor: crate::link::slug(text),
        parent,
    }
}

fn document(name: &str, headings: Vec<OutlineHeading>) -> OutlineDocument {
    OutlineDocument {
        path: PathBuf::from("/書庫").join(name),
        relative: name.to_owned(),
        title: None,
        archived: false,
        headings,
    }
}

fn relatives(documents: &[OutlineDocument]) -> Vec<&str> {
    documents.iter().map(|d| d.relative.as_str()).collect()
}

#[test]
fn outline_lists_documents_in_tree_order_with_heading_levels() {
    let fixture = Fixture::new("outline-order");
    fixture.books.write("b.md", "# 乙\n");
    fixture
        .books
        .write("A.md", "前言\n\n## 一\n\n### 一之一\n\n## 二\n\n# 尾\n");
    fixture.books.write("notes/z.md", "# 筆記\n");
    fixture
        .books
        .write("notes/sub/x.md", "---\ntitle: 叉\n---\n## 次\n");
    drop(fixture.scanned());
    let all = outline(&fixture.registry, &fixture.entry, fixture.books.path()).unwrap();
    assert_eq!(
        relatives(&all),
        ["notes/sub/x.md", "notes/z.md", "A.md", "b.md"]
    );
    assert_eq!(
        all[2].headings,
        [
            OutlineHeading {
                level: 2,
                text: "一".to_owned(),
                anchor: "一".to_owned(),
                parent: None
            },
            heading(3, "一之一", Some(0)),
            heading(2, "二", None),
            heading(1, "尾", None),
        ]
    );
    assert_eq!(all[0].display_title(), "叉");
    assert_eq!(all[1].path, fixture.books.path().join("notes").join("z.md"));
}

#[test]
fn outline_of_a_subfolder_includes_only_its_documents() {
    let fixture = Fixture::new("outline-subfolder");
    fixture.books.write("a.md", "# 甲\n");
    fixture.books.write("notes/z.md", "# 筆記\n");
    fixture.books.write("notes/sub/x.md", "# 叉\n");
    fixture.books.write("notes2/y.md", "# 歪\n");
    drop(fixture.scanned());
    let notes = fixture.books.path().join("notes");
    let listed = outline(&fixture.registry, &fixture.entry, &notes).unwrap();
    assert_eq!(relatives(&listed), ["notes/sub/x.md", "notes/z.md"]);
    let elsewhere = std::env::temp_dir().join("voile-outline-elsewhere");
    assert!(
        outline(&fixture.registry, &fixture.entry, &elsewhere)
            .unwrap()
            .is_empty()
    );
    let missing = fixture.books.path().join("nothing");
    assert!(
        outline(&fixture.registry, &fixture.entry, &missing)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn outline_marks_archived_documents_and_needs_an_index() {
    let fixture = Fixture::new("outline-archived");
    fixture
        .books
        .write("a.md", "---\narchived: true\n---\n# 甲\n");
    let before = outline(&fixture.registry, &fixture.entry, fixture.books.path());
    assert!(matches!(before, Err(LibraryError::NotReady { .. })));
    drop(fixture.scanned());
    let listed = outline(&fixture.registry, &fixture.entry, fixture.books.path()).unwrap();
    assert!(listed[0].archived);
    assert_eq!(listed[0].headings.len(), 1);
}

#[test]
fn parents_follow_heading_levels() {
    let fixture = Fixture::new("outline-parents");
    fixture.books.write(
        "a.md",
        "### 深\n\n# 甲\n\n### 丙\n\n## 乙\n\n#### 丁\n\n## 戊\n",
    );
    drop(fixture.scanned());
    let listed = outline(&fixture.registry, &fixture.entry, fixture.books.path()).unwrap();
    let parents: Vec<Option<usize>> = listed[0].headings.iter().map(|h| h.parent).collect();
    assert_eq!(parents, [None, None, Some(1), Some(1), Some(3), Some(1)]);
    assert!(listed[0].has_children(1));
    assert!(!listed[0].has_children(2));
    assert!(listed[0].has_children(3));
    assert!(!listed[0].has_children(5));
    assert_eq!(listed[0].ancestors(4).collect::<Vec<_>>(), [3, 1]);
}

fn sample() -> Vec<OutlineDocument> {
    vec![
        document(
            "install.md",
            vec![
                heading(1, "Install", None),
                heading(2, "Windows 步驟", Some(0)),
                heading(3, "下載", Some(1)),
                heading(2, "Linux", Some(0)),
            ],
        ),
        document(
            "usage.md",
            vec![heading(1, "使用", None), heading(2, "下載檔案", Some(0))],
        ),
    ]
}

#[test]
fn empty_filter_shows_everything() {
    let all = filter_outline(&sample(), "  ", false);
    assert_eq!(
        all,
        [
            OutlineMatch {
                document: 0,
                headings: vec![0, 1, 2, 3]
            },
            OutlineMatch {
                document: 1,
                headings: vec![0, 1]
            },
        ]
    );
}

#[test]
fn matching_headings_keep_their_ancestors() {
    let found = filter_outline(&sample(), "下載", false);
    assert_eq!(
        found,
        [
            OutlineMatch {
                document: 0,
                headings: vec![0, 1, 2]
            },
            OutlineMatch {
                document: 1,
                headings: vec![0, 1]
            },
        ]
    );
}

#[test]
fn every_word_must_appear_in_the_heading_or_document_name() {
    let found = filter_outline(&sample(), "INSTALL 下載", false);
    assert_eq!(
        found,
        [OutlineMatch {
            document: 0,
            headings: vec![0, 1, 2]
        }]
    );
    assert!(filter_outline(&sample(), "linux 下載", false).is_empty());
}

#[test]
fn a_matching_document_name_shows_all_its_headings() {
    let found = filter_outline(&sample(), "usage", false);
    assert_eq!(
        found,
        [OutlineMatch {
            document: 1,
            headings: vec![0, 1]
        }]
    );
}

#[test]
fn archived_documents_are_left_out_unless_included() {
    let mut documents = sample();
    documents[0].archived = true;
    let without: Vec<usize> = filter_outline(&documents, "", false)
        .iter()
        .map(|m| m.document)
        .collect();
    assert_eq!(without, [1]);
    let with: Vec<usize> = filter_outline(&documents, "", true)
        .iter()
        .map(|m| m.document)
        .collect();
    assert_eq!(with, [0, 1]);
}
