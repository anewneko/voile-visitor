use std::fs;
use std::thread;
use std::time::Duration;

use super::Fixture;
use crate::graph::{GraphError, plan_rename_folder, rename_folder};
use crate::library::moves_after;
use crate::watch::{Depth, Watcher};

fn renamed(books: &Fixture, from: &str, to: &str) -> crate::graph::MoveReport {
    let plan = plan_rename_folder(&books.registry, &books.path(from), &books.path(to)).unwrap();
    rename_folder(&books.registry, &plan).unwrap()
}

#[test]
fn links_and_images_into_the_folder_follow_and_the_rest_stays_byte_for_byte() {
    let books = Fixture::new("folder");
    books.write(
        "index.md",
        "# 目錄\r\n\r\n[甲](notes/a.md#一) ![圖](notes/img/p.png)\r\n[根](/notes/a.md) [檔](notes/data.csv) [夾](notes/)\r\n[別](other.md)",
    );
    let untouched = "# 別的\r\n\r\n[目錄](index.md) `notes/a.md`\r\n\r\n";
    books.write("other.md", untouched);
    books.write(
        "sub/deep.md",
        "[甲](<../notes/a.md>) ![圖](./../notes/img/p.png)\n",
    );
    books.write("notes2/near.md", "[近](../notes2/near.md)\n");
    let inside = "# 一\r\n\r\n[乙](b.md) ![圖](img/p.png) [外](../other.md)\r\n[繞](../notes/b.md#二) [自](../notes/a.md)";
    books.write("notes/a.md", inside);
    books.write("notes/b.md", "## 二\n");
    books.write("notes/img/p.png", "PNG");
    books.write("notes/data.csv", "1,2");
    let report = renamed(&books, "notes", "新 筆記");
    assert!(!books.path("notes").exists());
    assert_eq!(books.read("新 筆記/img/p.png"), "PNG");
    assert_eq!(
        books.read("index.md"),
        "# 目錄\r\n\r\n[甲](<新 筆記/a.md#一>) ![圖](<新 筆記/img/p.png>)\r\n[根](</新 筆記/a.md>) [檔](<新 筆記/data.csv>) [夾](<新 筆記/>)\r\n[別](other.md)"
    );
    assert_eq!(books.read("other.md"), untouched);
    assert_eq!(books.read("notes2/near.md"), "[近](../notes2/near.md)\n");
    assert_eq!(
        books.read("sub/deep.md"),
        "[甲](<../新 筆記/a.md>) ![圖](<../新 筆記/img/p.png>)\n"
    );
    assert_eq!(
        books.read("新 筆記/a.md"),
        "# 一\r\n\r\n[乙](b.md) ![圖](img/p.png) [外](../other.md)\r\n[繞](b.md#二) [自](a.md)"
    );
    assert_eq!(report.updated.len(), 3);
    assert_eq!(report.skipped, []);
    assert_eq!(report.index_problem, None);
}

#[test]
fn every_document_inside_leaves_a_move_record() {
    let books = Fixture::new("folder-records");
    books.write("notes/a.md", "甲\n");
    books.write("notes/sub/b.md", "乙\n");
    books.write("c.md", "丙\n");
    renamed(&books, "notes", "papers");
    let mut records: Vec<_> = moves_after(&books.registry, &books.entry, 0)
        .unwrap()
        .into_iter()
        .map(|record| (record.from, record.to))
        .collect();
    records.sort();
    assert_eq!(
        records,
        [
            (books.path("notes/a.md"), books.path("papers/a.md")),
            (books.path("notes/sub/b.md"), books.path("papers/sub/b.md")),
        ]
    );
}

#[test]
fn only_the_case_can_change_and_links_follow() {
    let books = Fixture::new("folder-case");
    books.write("notes/a.md", "[乙](b.md)\n");
    books.write("notes/b.md", "乙\n");
    books.write("c.md", "[甲](notes/a.md)\n");
    renamed(&books, "notes", "Notes");
    let names: Vec<_> = fs::read_dir(books.entry.root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(names.contains(&"Notes".into()), "{names:?}");
    assert_eq!(books.read("c.md"), "[甲](Notes/a.md)\n");
    assert_eq!(books.read("Notes/a.md"), "[乙](b.md)\n");
}

#[test]
fn taken_ignored_and_root_places_are_refused_and_nothing_moves() {
    let books = Fixture::new("folder-refused");
    books.write("notes/a.md", "甲\n");
    books.write("taken/b.md", "乙\n");
    let plan = |from: &str, to: &str| {
        plan_rename_folder(&books.registry, &books.path(from), &books.path(to)).unwrap_err()
    };
    assert!(matches!(plan("notes", "taken"), GraphError::Exists { .. }));
    assert!(matches!(plan("notes", ".x"), GraphError::Unindexed { .. }));
    assert!(matches!(plan("notes", "notes"), GraphError::SamePath));
    assert!(matches!(plan("gone", "x"), GraphError::Read { .. }));
    let root = books.entry.root();
    let away = root.with_file_name("voile-elsewhere");
    assert!(matches!(
        plan_rename_folder(&books.registry, root, &away).unwrap_err(),
        GraphError::HoldsLibrary { .. }
    ));
    assert_eq!(books.read("notes/a.md"), "甲\n");
}

#[test]
fn a_failed_rename_changes_nothing_and_leaves_no_record() {
    let books = Fixture::new("folder-failed");
    books.write("notes/a.md", "甲\n");
    books.write("c.md", "[甲](notes/a.md)\n");
    let plan =
        plan_rename_folder(&books.registry, &books.path("notes"), &books.path("papers")).unwrap();
    let held = fs::File::open(books.path("notes/a.md")).unwrap();
    let error = rename_folder(&books.registry, &plan);
    drop(held);
    assert!(matches!(error, Err(GraphError::Move { .. })), "{error:?}");
    assert_eq!(books.read("c.md"), "[甲](notes/a.md)\n");
    assert!(books.path("notes/a.md").exists());
    let records = moves_after(&books.registry, &books.entry, 0).unwrap();
    assert_eq!(records, []);
}

#[test]
fn it_waits_for_watchers_inside_the_folder_to_close() {
    let books = Fixture::new("folder-watched");
    books.write("notes/sub/a.md", "甲\n");
    let _library = Watcher::new(books.entry.root(), Depth::Recursive, |_| {}).unwrap();
    let inner = Watcher::new(&books.path("notes/sub"), Depth::Shallow, |_| {}).unwrap();
    let blocked = fs::rename(books.path("notes"), books.path("papers"));
    assert!(blocked.is_err(), "監看子資料夾時系統應該拒絕改名");
    let closing = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        drop(inner);
    });
    renamed(&books, "notes", "papers");
    closing.join().unwrap();
    assert_eq!(books.read("papers/sub/a.md"), "甲\n");
}

#[test]
fn a_folder_holding_another_library_is_neither_renamed_nor_deleted() {
    let books = Fixture::new("folder-nested");
    books.write("notes/a.md", "甲\n");
    books.write("notes/inner/b.md", "乙\n");
    let other = Fixture::new("folder-nested-other");
    let mut registry = books.registry.clone();
    registry.add(other.entry.root()).unwrap();
    let place = |path: &std::path::Path| {
        let text = path.to_string_lossy().replace('\\', "\\\\");
        text.trim_matches('"').to_owned()
    };
    let list = fs::read_to_string(registry.file()).unwrap();
    let nested = list.replace(
        &place(other.entry.root()),
        &place(&books.path("notes/inner")),
    );
    assert_ne!(list, nested);
    fs::write(registry.file(), nested).unwrap();
    registry.reload().unwrap();
    let notes = books.path("notes");
    assert!(matches!(
        plan_rename_folder(&registry, &notes, &books.path("x")),
        Err(GraphError::HoldsLibrary { name }) if name == "inner"
    ));
    assert!(matches!(
        crate::delete::plan_delete(&registry, &notes),
        Err(crate::delete::DeleteError::HoldsLibrary { name }) if name == "inner"
    ));
}
