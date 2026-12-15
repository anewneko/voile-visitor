use std::fs;

use super::Fixture;
use crate::graph::{GraphError, backlinks, execute, move_document, plan_move};

fn library_with_links(name: &str) -> Fixture {
    let fixture = Fixture::new(name);
    fixture.write("b.md", "# 乙\n\n回到 [甲](notes/a.md) 與 [自己](b.md#乙)\n");
    fixture.write(
        "notes/a.md",
        "[乙](../b.md#乙) [乙](/b.md)\r\n\r\n[ref]: <../b.md>\r\n",
    );
    fixture.write("c.md", "[沒關係](notes/a.md)\n");
    fixture.write("pic.png", "png");
    fixture.scan();
    fixture
}

#[test]
fn moving_updates_incoming_and_outgoing_links() {
    let fixture = library_with_links("move");
    let (plan, report) = move_document(
        &fixture.registry,
        &fixture.path("b.md"),
        &fixture.path("archive/2024/b.md"),
    )
    .unwrap();
    assert_eq!(plan.others.len(), 1);
    assert!(!fixture.path("b.md").exists());
    assert_eq!(
        fixture.read("archive/2024/b.md"),
        "# 乙\n\n回到 [甲](../../notes/a.md) 與 [自己](b.md#乙)\n"
    );
    assert_eq!(
        fixture.read("notes/a.md"),
        "[乙](../archive/2024/b.md#乙) [乙](/archive/2024/b.md)\r\n\r\n[ref]: <../archive/2024/b.md>\r\n"
    );
    assert_eq!(fixture.read("c.md"), "[沒關係](notes/a.md)\n");
    assert_eq!(report.updated.len(), 2);
    assert_eq!(report.skipped, []);
    assert_eq!(report.index_problem, None);
    let found = backlinks(&fixture.registry, &fixture.path("archive/2024/b.md"))
        .unwrap()
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].document.relative, "notes/a.md");
}

#[test]
fn renaming_in_place_only_touches_what_changes() {
    let fixture = library_with_links("rename");
    move_document(
        &fixture.registry,
        &fixture.path("b.md"),
        &fixture.path("乙 篇.md"),
    )
    .unwrap();
    assert_eq!(
        fixture.read("乙 篇.md"),
        "# 乙\n\n回到 [甲](notes/a.md) 與 [自己](<乙 篇.md#乙>)\n"
    );
    assert_eq!(
        fixture.read("notes/a.md"),
        "[乙](<../乙 篇.md#乙>) [乙](</乙 篇.md>)\r\n\r\n[ref]: <../乙 篇.md>\r\n"
    );
}

#[test]
fn files_changed_after_planning_are_skipped() {
    let fixture = library_with_links("conflict");
    let plan = plan_move(
        &fixture.registry,
        &fixture.path("b.md"),
        &fixture.path("z.md"),
    )
    .unwrap();
    fixture.write("notes/a.md", "[乙](../b.md) 使用者剛改過\n");
    let report = execute(&fixture.registry, &plan).unwrap();
    assert_eq!(fixture.read("notes/a.md"), "[乙](../b.md) 使用者剛改過\n");
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].0, fixture.path("notes/a.md"));
    assert!(fixture.path("z.md").exists());
}

#[test]
fn invalid_destinations_are_rejected_without_changes() {
    let fixture = library_with_links("reject");
    let from = fixture.path("b.md");
    let attempt = |to: std::path::PathBuf| plan_move(&fixture.registry, &from, &to).unwrap_err();
    assert!(matches!(
        attempt(fixture.path("c.md")),
        GraphError::Exists { .. }
    ));
    assert!(matches!(
        attempt(fixture.path("notes")),
        GraphError::Exists { .. } | GraphError::Unindexed { .. }
    ));
    assert!(matches!(
        attempt(fixture.path("b.txt")),
        GraphError::Unindexed { .. }
    ));
    assert!(matches!(
        attempt(fixture.path(".hidden/b.md")),
        GraphError::Unindexed { .. }
    ));
    assert!(matches!(
        attempt(fixture.path("b.md")),
        GraphError::SamePath
    ));
    let outside = std::env::temp_dir().join("voile-graph-elsewhere.md");
    assert!(matches!(
        attempt(outside.clone()),
        GraphError::OutsideLibrary { .. }
    ));
    assert!(matches!(
        plan_move(&fixture.registry, &outside, &from).unwrap_err(),
        GraphError::NotInLibrary { .. }
    ));
    assert!(fixture.path("b.md").exists());
    assert_eq!(fs::read_dir(fixture.entry.root()).unwrap().count(), 4);
}

#[cfg(windows)]
#[test]
fn case_only_renames_are_allowed_on_windows() {
    let fixture = library_with_links("case");
    move_document(
        &fixture.registry,
        &fixture.path("b.md"),
        &fixture.path("B.md"),
    )
    .unwrap();
    assert_eq!(
        fixture.read("notes/a.md"),
        "[乙](../B.md#乙) [乙](/B.md)\r\n\r\n[ref]: <../B.md>\r\n"
    );
    let names: Vec<String> = fs::read_dir(fixture.entry.root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"B.md".to_owned()));
}
