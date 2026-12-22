use std::fs;

use super::Fixture;
use crate::draft::ContentHash;
use crate::graph::{GraphError, execute, move_document, plan_move};
use crate::library::{find_move, moves_after};

#[test]
fn moving_leaves_a_record_with_the_old_content_hash() {
    let fixture = Fixture::new("moves-record");
    let text = "# 甲\n\n[乙](b.md)\n";
    let from = fixture.write("a.md", text);
    fixture.write("b.md", "# 乙\n");
    fixture.scan();
    let to = fixture.path("子/a.md");
    move_document(&fixture.registry, &from, &to).unwrap();
    assert_ne!(fixture.read("子/a.md"), text);

    let base = ContentHash::of(text);
    let found = find_move(&fixture.registry, &from, base).unwrap().unwrap();
    assert_eq!(
        (found.from.as_path(), found.to.as_path()),
        (from.as_path(), to.as_path())
    );
    assert_eq!(found.base, base);
    let other = ContentHash::of("別的內容");
    assert_eq!(find_move(&fixture.registry, &from, other).unwrap(), None);

    let all = moves_after(&fixture.registry, &fixture.entry, 0).unwrap();
    assert_eq!(all, std::slice::from_ref(&found));
    assert_eq!(
        moves_after(&fixture.registry, &fixture.entry, found.id).unwrap(),
        []
    );
}

#[test]
fn records_follow_one_another_in_order() {
    let fixture = Fixture::new("moves-order");
    let first = fixture.write("a.md", "甲\n");
    fixture.scan();
    let second = fixture.path("b.md");
    let third = fixture.path("c/c.md");
    move_document(&fixture.registry, &first, &second).unwrap();
    move_document(&fixture.registry, &second, &third).unwrap();
    let all = moves_after(&fixture.registry, &fixture.entry, 0).unwrap();
    let hops: Vec<_> = all
        .iter()
        .map(|record| (record.from.clone(), record.to.clone()))
        .collect();
    assert_eq!(hops, [(first, second.clone()), (second, third)]);
    assert!(all[0].id < all[1].id);
}

#[test]
fn a_failed_move_leaves_no_record() {
    let fixture = Fixture::new("moves-failed");
    let from = fixture.write("a.md", "甲\n");
    fixture.scan();
    let plan = plan_move(&fixture.registry, &from, &fixture.path("b.md")).unwrap();
    fs::remove_file(&from).unwrap();
    assert!(matches!(
        execute(&fixture.registry, &plan),
        Err(GraphError::Move { .. })
    ));
    assert_eq!(
        moves_after(&fixture.registry, &fixture.entry, 0).unwrap(),
        []
    );
}

#[test]
fn documents_outside_libraries_have_no_records() {
    let fixture = Fixture::new("moves-outside");
    let outside = std::env::temp_dir().join("voile-moves-outside.md");
    assert_eq!(
        find_move(&fixture.registry, &outside, ContentHash::of("")).unwrap(),
        None
    );
}
