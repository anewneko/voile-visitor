use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{
    CreateError, NameError, create_document, create_document_at, create_folder, document_name,
    folder_name, renamed_document, renamed_folder,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("voile-create-{}-{serial}", std::process::id()));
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

#[test]
fn a_missing_extension_is_added_and_nothing_else_changes() {
    for (input, expected) in [
        ("筆記", "筆記.md"),
        ("筆記.md", "筆記.md"),
        ("README.MD", "README.MD"),
        ("a.markdown", "a.markdown"),
        ("v1.2", "v1.2.md"),
        ("note.txt", "note.txt.md"),
        ("我的  筆記", "我的  筆記.md"),
        ("node_modules", "node_modules.md"),
        ("console", "console.md"),
        ("com10", "com10.md"),
    ] {
        assert_eq!(document_name(input).as_deref(), Ok(expected), "{input}");
    }
    assert_eq!(folder_name("v1.2 草稿").as_deref(), Ok("v1.2 草稿"));
}

#[test]
fn unusable_names_are_refused_with_the_reason() {
    let shared = [
        ("", NameError::Empty),
        (" \u{3000} ", NameError::Empty),
        ("a/b", NameError::Separator('/')),
        ("..\\b", NameError::Separator('\\')),
        ("a:b", NameError::Forbidden(':')),
        ("什麼?", NameError::Forbidden('?')),
        ("a\tb", NameError::Control),
        (" a", NameError::EdgeSpace),
        ("a ", NameError::EdgeSpace),
        (".md", NameError::Hidden),
        (".git", NameError::Hidden),
        ("a.", NameError::TrailingDot),
        ("CON", NameError::Reserved("CON".to_owned())),
        ("nul.md", NameError::Reserved("nul".to_owned())),
        ("Com1.tar.md", NameError::Reserved("Com1".to_owned())),
        ("lpt²", NameError::Reserved("lpt²".to_owned())),
    ];
    for (input, expected) in shared {
        assert_eq!(document_name(input), Err(expected.clone()), "{input:?}");
        assert_eq!(folder_name(input), Err(expected), "{input:?}");
    }
    for name in ["node_modules", "Node_Modules"] {
        let refused = Err(NameError::Skipped(name.to_owned()));
        assert_eq!(folder_name(name), refused);
    }
}

#[test]
fn the_length_limit_counts_the_added_extension() {
    let longest = "字".repeat(252);
    assert!(document_name(&longest).is_ok());
    let longer = "字".repeat(253);
    assert_eq!(document_name(&longer), Err(NameError::TooLong));
    assert!(folder_name(&longer).is_ok());
    assert_eq!(folder_name(&"字".repeat(256)), Err(NameError::TooLong));
}

#[test]
fn documents_and_folders_are_created_empty() {
    let dir = TempDir::new();
    let folder = create_folder(dir.path(), "草稿").unwrap();
    assert_eq!(folder, dir.path().join("草稿"));
    assert!(folder.is_dir());
    let path = create_document(&folder, "想法").unwrap();
    assert_eq!(path, folder.join("想法.md"));
    assert_eq!(fs::read(&path).unwrap(), b"");
    let chosen = create_document_at(&folder.join("另存")).unwrap();
    assert_eq!(chosen, folder.join("另存.md"));
    assert!(chosen.is_file());
}

#[test]
fn existing_files_are_never_touched() {
    let dir = TempDir::new();
    let existing = dir.path().join("筆記.md");
    fs::write(&existing, "原本的內容\n").unwrap();
    fs::create_dir(dir.path().join("資料夾.md")).unwrap();
    let exists = |result: Result<PathBuf, CreateError>, expected: &str| match result {
        Err(CreateError::Exists { name }) => assert_eq!(name, expected),
        other => panic!("應該說明已存在：{other:?}"),
    };
    exists(create_document(dir.path(), "筆記"), "筆記.md");
    exists(create_document(dir.path(), "筆記.md"), "筆記.md");
    exists(create_document_at(&existing), "筆記.md");
    exists(create_document(dir.path(), "資料夾"), "資料夾.md");
    exists(create_folder(dir.path(), "筆記.md"), "筆記.md");
    exists(create_folder(dir.path(), "資料夾.md"), "資料夾.md");
    assert_eq!(fs::read_to_string(&existing).unwrap(), "原本的內容\n");
}

#[test]
fn a_missing_folder_is_explained_and_not_created() {
    let dir = TempDir::new();
    let gone = dir.path().join("不見了");
    for result in [create_document(&gone, "a"), create_folder(&gone, "a")] {
        assert!(
            matches!(result, Err(CreateError::NoFolder { .. })),
            "{result:?}"
        );
    }
    assert!(!gone.exists());
}

#[test]
#[cfg(windows)]
fn a_folder_without_write_permission_is_explained() {
    let dir = TempDir::new();
    let existing = dir.path().join("a.md");
    fs::write(&existing, "內容\n").unwrap();
    let icacls = |arguments: &[&str]| {
        let status = std::process::Command::new("icacls")
            .arg(dir.path())
            .args(arguments)
            .output()
            .unwrap()
            .status;
        assert!(status.success());
    };
    icacls(&["/deny", "*S-1-1-0:(WD,AD)"]);
    let document = create_document(dir.path(), "b");
    let folder = create_folder(dir.path(), "c");
    let taken = create_document(dir.path(), "a");
    icacls(&["/remove:d", "*S-1-1-0"]);
    assert!(
        matches!(document, Err(CreateError::Denied { .. })),
        "{document:?}"
    );
    assert!(
        matches!(folder, Err(CreateError::Denied { .. })),
        "{folder:?}"
    );
    assert!(
        matches!(taken, Err(CreateError::Exists { .. })),
        "{taken:?}"
    );
    assert_eq!(fs::read_to_string(&existing).unwrap(), "內容\n");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_new_name_is_checked_like_a_new_file_and_may_only_change_its_case() {
    let dir = TempDir::new();
    let a = dir.path().join("a.md");
    fs::write(&a, "甲").unwrap();
    fs::create_dir(dir.path().join("notes")).unwrap();
    let document = |name| renamed_document(&a, name);
    assert_eq!(document("b").unwrap(), dir.path().join("b.md"));
    assert_eq!(document("A.md").unwrap(), dir.path().join("A.md"));
    assert!(matches!(document("x/y"), Err(CreateError::Name(_))));
    let folder = |name| renamed_folder(&dir.path().join("notes"), name);
    assert_eq!(folder("Notes").unwrap(), dir.path().join("Notes"));
    assert!(matches!(folder("a.md"), Err(CreateError::Exists { .. })));
    assert!(matches!(folder("node_modules"), Err(CreateError::Name(_))));
}
