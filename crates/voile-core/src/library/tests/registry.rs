use std::fs;

use super::TempDir;
use crate::language::{Language, Localized};
use crate::library::{LibraryError, Overlap, Registry, Scope};

#[test]
fn registered_libraries_survive_a_reload() {
    let config = TempDir::new("registry-reload");
    let books = TempDir::new("registry-reload-a");
    let more = TempDir::new("registry-reload-b");
    let mut registry = Registry::load(config.path()).unwrap();
    assert_eq!(registry.entries(), []);
    let first = registry.add(books.path()).unwrap();
    let second = registry.add(&more.path().join(".")).unwrap();
    assert_eq!(second.root(), more.path());
    let loaded = Registry::load(config.path()).unwrap();
    assert_eq!(loaded.entries(), [first.clone(), second.clone()]);
    assert_eq!(loaded.select(&Scope::All).len(), 2);
    assert_eq!(loaded.select(&Scope::One(second.id().clone())), [&second]);
    assert_ne!(first.id(), second.id());
    assert_eq!(first.id().as_str().len(), 64);
}

#[test]
fn overlapping_roots_are_refused_with_the_existing_library() {
    let config = TempDir::new("registry-overlap");
    let books = TempDir::new("registry-overlap-books");
    fs::create_dir_all(books.path().join("inner")).unwrap();
    let mut registry = Registry::load(config.path()).unwrap();
    let inner = registry.add(&books.path().join("inner")).unwrap();
    let error = registry.add(books.path()).unwrap_err();
    assert!(matches!(
        &error,
        LibraryError::Overlap { existing, overlap: Overlap::Contains, .. } if existing == &inner
    ));
    assert!(error.to_string().contains("inner"));
    let error = registry.add(&books.path().join("inner")).unwrap_err();
    assert!(matches!(
        error,
        LibraryError::Overlap {
            overlap: Overlap::Same,
            ..
        }
    ));
    fs::create_dir_all(books.path().join("inner").join("deeper")).unwrap();
    let error = registry
        .add(&books.path().join("inner").join("deeper"))
        .unwrap_err();
    assert!(matches!(
        error,
        LibraryError::Overlap {
            overlap: Overlap::Inside,
            ..
        }
    ));
    assert_eq!(registry.entries().len(), 1);
}

#[test]
fn overlaps_are_explained_in_the_chosen_language() {
    let config = TempDir::new("registry-overlap-language");
    let books = TempDir::new("registry-overlap-language-books");
    let inner = books.path().join("inner");
    fs::create_dir_all(&inner).unwrap();
    let mut registry = Registry::load(config.path()).unwrap();
    let name = registry.add(books.path()).unwrap().name();
    let error = registry.add(&inner).unwrap_err();
    let (inner, folder) = (inner.display(), books.path().display());
    assert_eq!(
        error.localized(Language::English),
        format!(
            "{inner} overlaps with the library \"{name}\" ({folder}): It's inside that library"
        )
    );
    assert_eq!(
        error.localized(Language::Japanese),
        format!(
            "{inner} は追加済みのライブラリ「{name}」（{folder}）と重なっています：そのライブラリの中に\
             あります"
        )
    );
}

#[cfg(windows)]
#[test]
fn overlap_ignores_case_and_trailing_separators() {
    let config = TempDir::new("registry-case");
    let books = TempDir::new("registry-case-books");
    let mut registry = Registry::load(config.path()).unwrap();
    registry.add(books.path()).unwrap();
    let shouted = format!("{}\\", books.path().display().to_string().to_uppercase());
    assert!(matches!(
        registry.add(std::path::Path::new(&shouted)),
        Err(LibraryError::Overlap {
            overlap: Overlap::Same,
            ..
        })
    ));
}

#[test]
fn similar_prefixes_are_not_overlaps() {
    let config = TempDir::new("registry-prefix");
    let parent = TempDir::new("registry-prefix-parent");
    fs::create_dir_all(parent.path().join("notes")).unwrap();
    fs::create_dir_all(parent.path().join("notes2")).unwrap();
    let mut registry = Registry::load(config.path()).unwrap();
    registry.add(&parent.path().join("notes")).unwrap();
    registry.add(&parent.path().join("notes2")).unwrap();
    assert_eq!(registry.entries().len(), 2);
}

#[test]
fn missing_folders_and_files_cannot_be_registered() {
    let config = TempDir::new("registry-missing");
    let books = TempDir::new("registry-missing-books");
    let file = books.write("a.md", "a");
    let mut registry = Registry::load(config.path()).unwrap();
    assert!(matches!(
        registry.add(&books.path().join("nope")),
        Err(LibraryError::NotADirectory { .. })
    ));
    assert!(matches!(
        registry.add(&file),
        Err(LibraryError::NotADirectory { .. })
    ));
}

#[test]
fn library_of_finds_the_owning_library() {
    let config = TempDir::new("registry-owner");
    let books = TempDir::new("registry-owner-books");
    let mut registry = Registry::load(config.path()).unwrap();
    let entry = registry.add(books.path()).unwrap();
    let inside = books.path().join("sub").join("a.md");
    assert_eq!(registry.library_of(&inside), Some(&entry));
    assert_eq!(entry.relative(&inside).as_deref(), Some("sub/a.md"));
    assert_eq!(registry.library_of(config.path()), None);
    assert_eq!(
        entry.name(),
        books.path().file_name().unwrap().to_string_lossy()
    );
}

#[test]
fn removing_forgets_the_library_and_discards_its_index() {
    let config = TempDir::new("registry-remove");
    let books = TempDir::new("registry-remove-books");
    let mut registry = Registry::load(config.path()).unwrap();
    let entry = registry.add(books.path()).unwrap();
    let index = registry.index_file(&entry);
    drop(crate::library::Library::open(&entry, &index).unwrap());
    assert!(index.exists());
    assert_eq!(registry.remove(entry.id()).unwrap(), Some(entry.clone()));
    registry.discard_index(&entry).unwrap();
    assert!(!index.exists());
    assert_eq!(registry.remove(entry.id()).unwrap(), None);
    assert_eq!(Registry::load(config.path()).unwrap().entries(), []);
}

#[test]
fn changes_by_another_program_are_kept() {
    let config = TempDir::new("registry-shared");
    let one = TempDir::new("registry-shared-one");
    let two = TempDir::new("registry-shared-two");
    let mut gui = Registry::load(config.path()).unwrap();
    let mut mcp = Registry::load(config.path()).unwrap();
    gui.add(one.path()).unwrap();
    mcp.add(two.path()).unwrap();
    gui.reload().unwrap();
    assert_eq!(gui.entries().len(), 2);
}

#[test]
fn corrupt_or_newer_registry_files_are_errors() {
    let config = TempDir::new("registry-corrupt");
    config.write("libraries.json", "{ not json");
    assert!(matches!(
        Registry::load(config.path()),
        Err(LibraryError::CorruptRegistry { .. })
    ));
    config.write("libraries.json", r#"{"version": 9, "libraries": []}"#);
    assert!(matches!(
        Registry::load(config.path()),
        Err(LibraryError::UnknownVersion { version: 9, .. })
    ));
}
