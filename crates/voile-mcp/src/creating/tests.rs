use std::fs;

use super::{CreateParams, create_book};
use crate::editing::Written;
use crate::fixture::Fixture;
use crate::reading::{ReadParams, read_book};
use crate::versions::Versions;

fn create(fixture: &Fixture, relative: &str, content: &str) -> Result<Written, String> {
    let params = CreateParams {
        library: "books".to_owned(),
        relative: relative.to_owned(),
        content: content.to_owned(),
    };
    create_book(fixture.options(), &Versions::default(), &params)
}

#[test]
fn creates_a_document_in_a_new_folder() {
    let fixture = Fixture::new("create");
    let content = "---\ntags: [主機]\n---\n# 新主機\n\n密碼：>!hunter2!<";
    let written = create(&fixture, "整理/新.md", content).unwrap();
    assert_eq!(written.book.relative, "整理/新.md");
    assert_eq!(written.book.title, "新主機");
    assert_eq!(written.book.tags, ["主機"]);
    assert_eq!(fs::read_to_string(&written.book.path).unwrap(), content);
    let params = ReadParams {
        path: "整理/新.md".to_owned(),
        library: None,
    };
    let read = read_book(fixture.options(), &params).unwrap();
    assert!(read.content.ends_with("密碼：>!（已遮蔽）!<"));
}

#[test]
fn an_existing_file_is_never_replaced() {
    let fixture = Fixture::new("create-existing");
    let path = fixture.write("書.md", "原本\n");
    for relative in ["書.md", "書.MD"] {
        let refusal = create(&fixture, relative, "新的\n").unwrap_err();
        assert!(refusal.contains("已經存在"), "{refusal}");
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), "原本\n");
}

#[test]
fn positions_outside_the_library_are_refused() {
    let fixture = Fixture::new("create-outside");
    let absolute = fixture.config().join("x.md").display().to_string();
    for relative in [
        "../config/x.md",
        "a/../../config/x.md",
        &absolute,
        ".git/x.md",
        "x.txt",
    ] {
        assert!(create(&fixture, relative, "x\n").is_err(), "{relative}");
    }
    assert!(!fixture.config().join("x.md").exists());
    assert_eq!(fs::read_dir(fixture.books()).unwrap().count(), 0);
}

#[test]
fn markers_that_do_not_work_are_refused() {
    let fixture = Fixture::new("create-exposed");
    let refusal = create(&fixture, "新.md", "# >!hunter2!<\n").unwrap_err();
    assert!(refusal.contains("1 處防窺沒有生效"), "{refusal}");
    assert_eq!(fs::read_dir(fixture.books()).unwrap().count(), 0);
}

#[test]
fn a_missing_library_folder_is_not_created_again() {
    let fixture = Fixture::new("create-missing");
    fs::remove_dir_all(fixture.books()).unwrap();
    let refusal = create(&fixture, "新.md", "x\n").unwrap_err();
    assert!(refusal.contains("無法使用"), "{refusal}");
    assert!(!fixture.books().exists());
}
