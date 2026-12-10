use std::fs;

use rusqlite::Connection;

use super::{Fixture, relatives};
use crate::library::Library;

#[test]
fn a_corrupt_index_is_replaced_and_rescanned() {
    let fixture = Fixture::new("index-corrupt");
    fixture.books.write("a.md", "# 甲\n");
    let file = fixture.registry.index_file(&fixture.entry);
    drop(fixture.scanned());
    fs::write(
        &file,
        b"this is not a sqlite database at all, just garbage bytes",
    )
    .unwrap();
    let mut library = fixture.open();
    assert!(library.was_rebuilt());
    assert_eq!(library.count().unwrap(), 0);
    library.scan(|_| {}).unwrap();
    assert_eq!(relatives(&library), ["a.md"]);
}

#[test]
fn a_truncated_index_is_replaced() {
    let fixture = Fixture::new("index-truncated");
    fixture.books.write("a.md", "# 甲\n");
    let file = fixture.registry.index_file(&fixture.entry);
    drop(fixture.scanned());
    let bytes = fs::read(&file).unwrap();
    fs::write(&file, &bytes[..bytes.len().min(100)]).unwrap();
    let library = fixture.open();
    assert!(library.was_rebuilt());
}

#[test]
fn an_index_of_another_version_or_root_is_reset() {
    let fixture = Fixture::new("index-version");
    fixture.books.write("a.md", "# 甲\n");
    let file = fixture.registry.index_file(&fixture.entry);
    drop(fixture.scanned());
    let connection = Connection::open(&file).unwrap();
    connection
        .execute("UPDATE meta SET value = '0' WHERE key = 'version'", [])
        .unwrap();
    drop(connection);
    let library = fixture.open();
    assert!(library.was_rebuilt());
    assert_eq!(library.count().unwrap(), 0);
    drop(library);
    let connection = Connection::open(&file).unwrap();
    connection
        .execute("UPDATE meta SET value = 'elsewhere' WHERE key = 'root'", [])
        .unwrap();
    drop(connection);
    assert!(fixture.open().was_rebuilt());
    assert!(!fixture.open().was_rebuilt());
}

#[test]
fn the_index_uses_wal_and_two_programs_can_share_it() {
    let fixture = Fixture::new("index-shared");
    fixture.books.write("a.md", "# 甲\n");
    let file = fixture.registry.index_file(&fixture.entry);
    let mut gui = fixture.open();
    let mut mcp = Library::open(&fixture.entry, &file).unwrap();
    gui.scan(|_| {}).unwrap();
    assert_eq!(mcp.count().unwrap(), 1);
    let b = fixture.books.write("b.md", "# 乙\n");
    mcp.apply(std::slice::from_ref(&b)).unwrap();
    gui.apply(&[b]).unwrap();
    assert_eq!(relatives(&gui), ["a.md", "b.md"]);
    let mode: String = Connection::open(&file)
        .unwrap()
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn the_index_lives_in_the_config_dir_not_the_library() {
    let fixture = Fixture::new("index-location");
    fixture.books.write("a.md", "# 甲\n");
    drop(fixture.scanned());
    let file = fixture.registry.index_file(&fixture.entry);
    assert!(file.starts_with(fixture.config.path().join("libraries")));
    assert_eq!(
        file.parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy(),
        fixture.entry.id().as_str()
    );
    assert_eq!(fs::read_dir(fixture.books.path()).unwrap().count(), 1);
}
