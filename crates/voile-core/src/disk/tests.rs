use std::fs;

use super::{PathKind, path_kind};

#[test]
fn tells_folders_files_and_missing_paths_apart() {
    let root = std::env::temp_dir().join(format!("voile-disk-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("a.md");
    fs::write(&file, "內容").unwrap();
    assert_eq!(path_kind(&root), PathKind::Folder);
    assert_eq!(path_kind(&file), PathKind::File);
    assert_eq!(path_kind(&root.join("b.md")), PathKind::Missing);
    fs::remove_dir_all(&root).unwrap();
}
