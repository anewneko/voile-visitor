use std::fs;

use super::{Fixture, aside};
use crate::organize::{
    Destination, Insertion, OrganizeError, Role, Target, Warning, execute, plan_move_blocks,
};

fn library(name: &str) -> Fixture {
    let fixture = Fixture::new(name);
    fixture.write(
        "a.md",
        "# 甲\r\n\r\n段一 [看](#範例)\r\n\r\n## 範例\r\n\r\n內容 [回](#尾) ![圖](pic.png)\r\n\r\n## 尾\r\n",
    );
    fixture.write("b.md", "# 乙\n\n## 範例\n\n原有 [x](a.md#範例)\n");
    fixture.write(
        "c.md",
        "[a](a.md#範例) [b](b.md#範例) [c](a.md#尾) [d](a.md)\n",
    );
    fixture.scan();
    fixture
}

fn existing(fixture: &Fixture, at: Insertion) -> Target {
    Target::Existing {
        path: fixture.path("b.md"),
        at,
    }
}

#[test]
fn moving_to_the_end_keeps_other_bytes_and_updates_links() {
    let fixture = library("move-end");
    let plan = plan_move_blocks(
        &fixture.registry,
        &fixture.path("a.md"),
        2..4,
        &existing(&fixture, Insertion::End),
    )
    .unwrap();
    assert_eq!(plan.changes[0].role, Role::Receives(2));
    assert_eq!(plan.changes[1].role, Role::Gives(2));
    let report = execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("a.md"),
        "# 甲\r\n\r\n段一 [看](b.md#範例-1)\r\n\r\n## 尾\r\n"
    );
    assert_eq!(
        fixture.read("b.md"),
        "# 乙\n\n## 範例\n\n原有 [x](#範例-1)\n\n## 範例\n\n內容 [回](a.md#尾) ![圖](pic.png)\n"
    );
    assert_eq!(
        fixture.read("c.md"),
        "[a](b.md#範例-1) [b](b.md#範例) [c](a.md#尾) [d](a.md)\n"
    );
    assert_eq!(report.updated, [(fixture.path("c.md"), 1)]);
    assert_eq!(report.skipped, []);
}

#[test]
fn inserting_before_a_namesake_renames_the_existing_anchor() {
    let fixture = library("move-before");
    let plan = plan_move_blocks(
        &fixture.registry,
        &fixture.path("a.md"),
        2..4,
        &existing(&fixture, Insertion::AfterHeading(0)),
    )
    .unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("b.md"),
        "# 乙\n\n## 範例\n\n內容 [回](a.md#尾) ![圖](pic.png)\n\n## 範例\n\n原有 [x](#範例)\n"
    );
    assert_eq!(
        fixture.read("c.md"),
        "[a](b.md#範例) [b](b.md#範例-1) [c](a.md#尾) [d](a.md)\n"
    );
    assert_eq!(
        plan.map.moved(&fixture.path("b.md"), Some("範例")),
        Some(Destination::new(&fixture.path("b.md"), Some("範例-1")))
    );
}

#[test]
fn moving_into_a_new_document_rebases_relative_links() {
    let fixture = library("move-new");
    let target = Target::New(fixture.path("子/新.md"));
    let plan = plan_move_blocks(&fixture.registry, &fixture.path("a.md"), 2..4, &target).unwrap();
    assert_eq!(plan.changes[0].role, Role::Created);
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("子/新.md"),
        "## 範例\r\n\r\n內容 [回](../a.md#尾) ![圖](../pic.png)\r\n"
    );
    assert_eq!(
        fixture.read("a.md"),
        "# 甲\r\n\r\n段一 [看](子/新.md#範例)\r\n\r\n## 尾\r\n"
    );
}

#[test]
fn moving_the_last_block_drops_the_blank_line_before_it() {
    let fixture = library("move-last");
    let plan = plan_move_blocks(
        &fixture.registry,
        &fixture.path("a.md"),
        4..5,
        &existing(&fixture, Insertion::SectionEnd(1)),
    )
    .unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(
        fixture.read("a.md"),
        "# 甲\r\n\r\n段一 [看](#範例)\r\n\r\n## 範例\r\n\r\n內容 [回](b.md#尾) ![圖](pic.png)\r\n"
    );
    assert_eq!(
        fixture.read("b.md"),
        "# 乙\n\n## 範例\n\n原有 [x](a.md#範例)\n\n## 尾\n"
    );
}

#[test]
fn frontmatter_cannot_be_moved() {
    let fixture = Fixture::new("move-frontmatter");
    let source = fixture.write("a.md", "---\ntitle: 甲\n---\n\n內容\n");
    fixture.write("b.md", "乙\n");
    fixture.scan();
    let target = Target::Existing {
        path: fixture.path("b.md"),
        at: Insertion::Start,
    };
    assert!(matches!(
        plan_move_blocks(&fixture.registry, &source, 0..1, &target),
        Err(OrganizeError::NothingToMove)
    ));
    let plan = plan_move_blocks(&fixture.registry, &source, 0..2, &target).unwrap();
    execute(&fixture.registry, &plan, aside).unwrap();
    assert_eq!(fixture.read("a.md"), "---\ntitle: 甲\n---\n");
    assert_eq!(fixture.read("b.md"), "內容\n\n乙\n");
}

#[test]
fn the_source_cannot_be_the_target() {
    let fixture = library("move-same");
    let target = Target::Existing {
        path: fixture.path("a.md"),
        at: Insertion::End,
    };
    assert!(matches!(
        plan_move_blocks(&fixture.registry, &fixture.path("a.md"), 1..2, &target),
        Err(OrganizeError::SameDocument)
    ));
}

#[test]
fn a_document_changed_after_planning_stops_everything() {
    let fixture = library("move-changed");
    let plan = plan_move_blocks(
        &fixture.registry,
        &fixture.path("a.md"),
        2..4,
        &existing(&fixture, Insertion::End),
    )
    .unwrap();
    fs::write(fixture.path("a.md"), "改過了\n").unwrap();
    let before = fixture.read("b.md");
    assert!(matches!(
        execute(&fixture.registry, &plan, aside),
        Err(OrganizeError::Changed { .. })
    ));
    assert_eq!(fixture.read("b.md"), before);
    assert_eq!(fixture.read("a.md"), "改過了\n");
}

#[test]
fn definitions_left_behind_are_reported() {
    let fixture = Fixture::new("move-dangling");
    let source = fixture.write(
        "a.md",
        "甲 [說明][ref] 與註[^1]\n\n乙 [x][in]\n\n[in]: c.md\n\n[ref]: b.md\n\n[^1]: 註腳\n",
    );
    fixture.write("b.md", "乙\n");
    fixture.scan();
    let target = Target::New(fixture.path("n.md"));
    let plan = plan_move_blocks(&fixture.registry, &source, 0..3, &target).unwrap();
    assert_eq!(
        plan.warnings,
        [Warning::Dangling {
            path: source,
            labels: vec!["ref".to_owned(), "^1".to_owned()],
        }]
    );
}
