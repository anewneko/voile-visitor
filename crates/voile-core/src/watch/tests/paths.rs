use std::path::Path;

use crate::watch::{concerns, same_path};

#[test]
fn identical_paths_are_the_same() {
    assert!(same_path(
        Path::new("/notes/a.md"),
        Path::new("/notes/a.md")
    ));
    assert!(!same_path(
        Path::new("/notes/a.md"),
        Path::new("/notes/b.md")
    ));
}

#[cfg(windows)]
#[test]
fn case_and_separators_do_not_matter_on_windows() {
    assert!(same_path(
        Path::new(r"C:\Notes\Read Me.md"),
        Path::new("c:/notes/read me.md")
    ));
}

#[test]
fn a_change_concerns_the_file_itself_or_its_folder() {
    let file = Path::new("/notes/a.md");
    assert!(concerns(Path::new("/notes/a.md"), file));
    assert!(concerns(Path::new("/notes"), file));
    assert!(!concerns(Path::new("/notes/b.md"), file));
    assert!(!concerns(Path::new("/other"), file));
    assert!(!concerns(Path::new("/notes/a.md/x"), file));
}
