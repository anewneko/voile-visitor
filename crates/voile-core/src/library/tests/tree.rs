use std::fs;
use std::path::{Path, PathBuf};

use super::Fixture;
use crate::library::{Folder, LibraryError, document_tree, is_indexed_name, vanished_folders};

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

#[test]
fn added_folders_are_listed_even_without_documents() {
    let root = Path::new("/書庫");
    let mut tree = Folder::build(root, ["b/x.md", "z.md"]);
    tree.add_folders([
        root.join("c"),
        root.join("a").join("deep"),
        root.join("b"),
        root.to_path_buf(),
        root.join(".git"),
        PathBuf::from("/別處/d"),
    ]);
    assert_eq!(names(&tree), (vec!["a", "b", "c"], vec!["z.md"]));
    assert_eq!(names(&tree.folders[0]), (vec!["deep"], vec![]));
    assert_eq!(tree.folders[0].folders[0].path, root.join("a").join("deep"));
    assert_eq!(names(&tree.folders[1]), (vec![], vec!["x.md"]));
    assert_eq!(tree.document_count(), 2);
}

#[test]
#[cfg(windows)]
fn an_added_folder_matches_the_listed_one_without_case() {
    let root = Path::new("/書庫");
    let mut tree = Folder::build(root, ["Notes/x.md"]);
    tree.add_folders([root.join("notes").join("new")]);
    assert_eq!(names(&tree), (vec!["Notes"], vec![]));
    assert_eq!(names(&tree.folders[0]), (vec!["new"], vec!["x.md"]));
}

#[test]
fn folders_vanish_when_deleted_or_when_their_library_is_removed() {
    let mut fixture = Fixture::new("vanished");
    let kept = fixture.books.path().join("kept");
    let deleted = fixture.books.path().join("deleted");
    fs::create_dir(&kept).unwrap();
    let folders = [kept.clone(), deleted.clone()];
    assert_eq!(vanished_folders(&fixture.registry, &folders), [deleted]);
    let id = fixture.entry.id().clone();
    fixture.registry.remove(&id).unwrap();
    assert_eq!(vanished_folders(&fixture.registry, &folders), folders);
}

#[test]
fn folders_are_kept_while_the_library_cannot_be_reached() {
    let fixture = Fixture::new("unreachable");
    let folders = [fixture.books.path().join("notes")];
    fs::remove_dir_all(fixture.books.path()).unwrap();
    let vanished = vanished_folders(&fixture.registry, &folders);
    assert_eq!(vanished, Vec::<PathBuf>::new());
}
