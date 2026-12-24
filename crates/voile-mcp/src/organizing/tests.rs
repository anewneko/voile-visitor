use std::fs;

use super::{MoveParams, move_book, set_archived};
use crate::fixture::{Fixture, write_under};
use crate::listing::{CatalogParams, catalog};
use crate::reading::ReadParams;

fn moving(path: &str, to: &str) -> MoveParams {
    MoveParams {
        path: path.to_owned(),
        library: None,
        to: to.to_owned(),
    }
}

fn book(path: &str) -> ReadParams {
    ReadParams {
        path: path.to_owned(),
        library: None,
    }
}

fn listed(fixture: &Fixture, include_archived: bool) -> Vec<String> {
    let params = CatalogParams {
        include_archived,
        ..CatalogParams::default()
    };
    catalog(fixture.options(), &params)
        .unwrap()
        .books
        .into_iter()
        .map(|book| book.relative)
        .collect()
}

#[test]
fn moves_a_book_and_rewrites_the_links_to_it() {
    let fixture = Fixture::new("move");
    let from = fixture.write("舊.md", "# 舊\n\n[圖](圖.png)\n");
    let referrer = fixture.write("目錄.md", "[看](舊.md#舊)\n[別的](別的.md)\n");
    let result = move_book(fixture.options(), &moving("舊.md", "整理/新 檔.md")).unwrap();
    let to = fixture.books().join("整理").join("新 檔.md");
    assert!(!from.exists());
    assert_eq!(result.from, from);
    assert_eq!(result.book.path, to);
    assert_eq!(result.book.relative, "整理/新 檔.md");
    assert_eq!(result.book.title, "舊");
    assert!(result.skipped.is_empty());
    assert_eq!(
        fs::read_to_string(&referrer).unwrap(),
        "[看](<整理/新 檔.md#舊>)\n[別的](別的.md)\n"
    );
    assert_eq!(
        fs::read_to_string(&to).unwrap(),
        "# 舊\n\n[圖](../圖.png)\n"
    );
    let updated: Vec<_> = result.updated.iter().map(|u| (&u.path, u.links)).collect();
    assert!(updated.contains(&(&referrer, 1)), "{updated:?}");
    assert!(updated.contains(&(&to, 1)), "{updated:?}");
    assert_eq!(listed(&fixture, false), ["整理/新 檔.md", "目錄.md"]);
}

#[test]
fn renames_with_an_absolute_destination() {
    let fixture = Fixture::new("move-absolute");
    let from = fixture.write("a.md", "內文\n");
    let to = fixture.books().join("b.md");
    let result = move_book(
        fixture.options(),
        &moving(&from.display().to_string(), &to.display().to_string()),
    )
    .unwrap();
    assert_eq!(result.book.path, to);
    assert!(result.updated.is_empty());
    assert_eq!(fs::read_to_string(&to).unwrap(), "內文\n");
    assert_eq!(listed(&fixture, false), ["b.md"]);
}

#[test]
fn refuses_destinations_the_core_does_not_allow() {
    let mut fixture = Fixture::new("move-refuse");
    let from = fixture.write("書.md", "內文\n");
    fixture.write("已有.md", "已有\n");
    let other = fixture.add_library("move-other", "別的書庫");
    let elsewhere = other.root().join("書.md").display().to_string();
    for to in [
        "已有.md",
        "書.txt",
        ".隱藏/書.md",
        "../外.md",
        "",
        "書.md",
        &elsewhere,
    ] {
        let error = move_book(fixture.options(), &moving("書.md", to)).unwrap_err();
        assert!(!error.is_empty(), "{to}");
    }
    assert_eq!(fs::read_to_string(&from).unwrap(), "內文\n");
    assert_eq!(
        fs::read_to_string(fixture.books().join("已有.md")).unwrap(),
        "已有\n"
    );
}

#[test]
fn refuses_to_move_files_the_library_does_not_hold() {
    let fixture = Fixture::new("move-outside");
    let outside = write_under(fixture.config(), "外.md", "外\n");
    let wanted = moving(&outside.display().to_string(), "外.md");
    assert!(move_book(fixture.options(), &wanted).is_err());
    assert!(outside.exists());
    assert!(!fixture.books().join("外.md").exists());
}

#[test]
fn archives_and_unarchives_a_book() {
    let fixture = Fixture::new("archive");
    let original = "---\ntitle: 書\n---\n內文\n";
    let path = fixture.write("書.md", original);
    fixture.write("別的.md", "別的\n");
    let archived = set_archived(fixture.options(), &book("書.md"), true).unwrap();
    assert!(archived.written);
    assert!(archived.book.archived);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\ntitle: 書\narchived: true\n---\n內文\n"
    );
    assert_eq!(listed(&fixture, false), ["別的.md"]);
    assert_eq!(listed(&fixture, true), ["別的.md", "書.md"]);
    let again = set_archived(fixture.options(), &book("書.md"), true).unwrap();
    assert!(!again.written);
    let restored = set_archived(fixture.options(), &book("書.md"), false).unwrap();
    assert!(restored.written);
    assert!(!restored.book.archived);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    assert_eq!(listed(&fixture, false), ["別的.md", "書.md"]);
}

#[test]
fn explains_why_an_archive_mark_cannot_be_written() {
    let fixture = Fixture::new("archive-invalid");
    let text = "---\ntitle: [壞\n---\n";
    let path = fixture.write("書.md", text);
    let error = set_archived(fixture.options(), &book("書.md"), true).unwrap_err();
    assert!(error.contains("不是有效的 YAML"), "{error}");
    assert!(error.contains("書.md"), "{error}");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_book_without_frontmatter_returns_to_its_original_text() {
    let fixture = Fixture::new("archive-round-trip");
    let original = "# 書\r\n內文\r\n";
    let path = fixture.write("書.md", original);
    set_archived(fixture.options(), &book("書.md"), true).unwrap();
    set_archived(fixture.options(), &book("書.md"), false).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    set_archived(fixture.options(), &book("書.md"), true).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\r\narchived: true\r\n---\r\n# 書\r\n內文\r\n"
    );
}
