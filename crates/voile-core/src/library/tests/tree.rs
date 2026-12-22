use std::path::Path;

use super::Fixture;
use crate::library::{Folder, LibraryError, document_tree, is_indexed_name};

fn names(folder: &Folder) -> (Vec<&str>, Vec<&str>) {
    (
        folder.folders.iter().map(|f| f.name.as_str()).collect(),
        folder.documents.iter().map(|d| d.name.as_str()).collect(),
    )
}

#[test]
fn folders_come_first_and_names_sort_without_case() {
    let root = Path::new("/書庫");
    let tree = Folder::build(
        root,
        [
            "b.md",
            "A.md",
            "notes/z.md",
            "Archive/old.md",
            "notes/sub/x.md",
            "a.md",
        ],
    );
    assert_eq!(
        names(&tree),
        (vec!["Archive", "notes"], vec!["A.md", "a.md", "b.md"])
    );
    let notes = &tree.folders[1];
    assert_eq!(names(notes), (vec!["sub"], vec!["z.md"]));
    assert_eq!(notes.path, root.join("notes"));
    assert_eq!(
        notes.folders[0].documents[0].path,
        root.join("notes").join("sub").join("x.md")
    );
    assert_eq!(tree.document_count(), 6);
}

#[test]
fn empty_parts_are_ignored() {
    let tree = Folder::build(Path::new("/r"), ["", "a//b.md"]);
    assert_eq!(names(&tree), (vec!["a"], vec![]));
    assert_eq!(tree.document_count(), 1);
}

#[test]
fn the_tree_lists_what_the_index_holds() {
    let fixture = Fixture::new("tree");
    fixture.books.write("索引.md", "# 索引\n");
    fixture.books.write("notes/navigation.md", "# 導覽\n");
    fixture.books.write("notes/picture.png", "不是文件");
    fixture.books.write(".git/HEAD.md", "略過的資料夾");
    let error = document_tree(&fixture.registry, &fixture.entry).unwrap_err();
    assert!(matches!(error, LibraryError::NotReady { .. }), "{error:?}");
    let _library = fixture.scanned();
    let tree = document_tree(&fixture.registry, &fixture.entry).unwrap();
    assert_eq!(tree.path, fixture.entry.root());
    assert_eq!(names(&tree), (vec!["notes"], vec!["索引.md"]));
    assert_eq!(names(&tree.folders[0]), (vec![], vec!["navigation.md"]));
    assert!(
        tree.folders[0]
            .documents
            .iter()
            .all(|d| is_indexed_name(&d.name))
    );
    assert!(tree.folders[0].documents[0].path.is_file());
}
