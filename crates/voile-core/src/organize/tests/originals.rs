use std::fs;
use std::path::{Path, PathBuf};

use super::{Fixture, aside};
use crate::delete::{RecycleError, RecycleFault};
use crate::draft::ContentHash;
use crate::language::{Language, Reason};
use crate::library::find_move;
use crate::organize::{MergeOptions, OrganizeError, Reorganization, execute, plan_merge};

const A: &str = "# 甲\n\n甲文\n";
const B: &str = "# 乙\n\n乙文\n";
const C: &str = "# 丙\n\n丙文\n";
const MERGED: &str = "# 甲\n\n甲文\n\n# 乙\n\n乙文\n\n# 丙\n\n丙文\n";

fn planned(name: &str) -> (Fixture, [PathBuf; 3], Reorganization) {
    let fixture = Fixture::new(name);
    let paths = [
        fixture.write("a.md", A),
        fixture.write("b.md", B),
        fixture.write("c.md", C),
    ];
    fixture.write("o.md", "[1](b.md) [2](c.md)\n");
    fixture.scan();
    let plan = plan_merge(
        &fixture.registry,
        &paths,
        MergeOptions::default(),
        Language::TraditionalChinese,
    )
    .unwrap();
    (fixture, paths, plan)
}

fn moved_to(fixture: &Fixture, path: &Path, text: &str) -> Option<PathBuf> {
    find_move(&fixture.registry, path, ContentHash::of(text))
        .unwrap()
        .map(|record| record.to)
}

#[test]
fn without_a_recycle_bin_the_originals_stay_and_the_rest_is_done() {
    for problem in [
        (|_| Err(RecycleError::Unsupported)) as crate::delete::Recycle,
        |_| Err(RecycleError::Disabled),
        |_| Err(RecycleError::TooBig),
        |_| {
            Err(RecycleError::Failed(RecycleFault::System(
                "使用中".to_owned(),
            )))
        },
    ] {
        let (fixture, paths, plan) = planned("merge-no-bin");
        let reason = Reason::new(problem(&paths[1]).unwrap_err());
        let report = execute(&fixture.registry, &plan, problem).unwrap();
        assert_eq!(report.deleted, Vec::<PathBuf>::new());
        assert_eq!(
            report.kept,
            [
                (paths[1].clone(), reason.clone()),
                (paths[2].clone(), reason)
            ]
        );
        assert_eq!(fixture.read("a.md"), MERGED);
        assert_eq!(fixture.read("b.md"), B);
        assert_eq!(fixture.read("c.md"), C);
        assert_eq!(fixture.read("o.md"), "[1](a.md#乙) [2](a.md#丙)\n");
        assert_eq!(moved_to(&fixture, &paths[1], B), None);
        assert_eq!(report.index_problem, None);
    }
}

#[test]
fn only_the_originals_that_do_not_fit_stay() {
    let (fixture, paths, plan) = planned("merge-one-too-big");
    let report = execute(&fixture.registry, &plan, |path| {
        if path.ends_with("b.md") {
            Err(RecycleError::TooBig)
        } else {
            aside(path)
        }
    })
    .unwrap();
    assert_eq!(report.deleted, [paths[2].clone()]);
    assert_eq!(report.kept.len(), 1);
    assert_eq!(fixture.read("b.md"), B);
    assert_eq!(fixture.read("c.recycled"), C);
    assert_eq!(moved_to(&fixture, &paths[1], B), None);
    assert_eq!(moved_to(&fixture, &paths[2], C), Some(paths[0].clone()));
}

#[test]
fn originals_are_recycled_only_after_the_merged_document_is_on_disk() {
    let (fixture, _, plan) = planned("merge-order");
    let report = execute(&fixture.registry, &plan, |path| {
        assert_eq!(
            fs::read_to_string(path.with_file_name("a.md")).unwrap(),
            MERGED
        );
        aside(path)
    })
    .unwrap();
    assert_eq!(report.deleted.len(), 2);
}

#[test]
fn a_merged_document_that_changes_again_keeps_the_remaining_originals() {
    let (fixture, paths, plan) = planned("merge-lost");
    let report = execute(&fixture.registry, &plan, |path| {
        fs::write(path.with_file_name("a.md"), "被改掉\n").unwrap();
        aside(path)
    })
    .unwrap();
    assert_eq!(report.deleted, [paths[1].clone()]);
    assert_eq!(report.kept.len(), 1);
    assert_eq!(fixture.read("c.md"), C);
}

#[test]
fn nothing_is_recycled_when_the_merged_document_cannot_be_written() {
    let (fixture, paths, mut plan) = planned("merge-unwritable");
    plan.changes[0].path = fixture.path("b.md/none.md");
    plan.changes[0].base = None;
    let result = execute(&fixture.registry, &plan, |_| panic!("不可刪除"));
    assert!(matches!(result, Err(OrganizeError::Interrupted { .. })));
    assert!(paths.iter().all(|path| path.exists()));
}

#[test]
fn an_original_changed_during_the_merge_stays() {
    let (fixture, paths, plan) = planned("merge-touched");
    let report = execute(&fixture.registry, &plan, |path| {
        fs::write(path.with_file_name("c.md"), "剛剛改過\n").unwrap();
        aside(path)
    })
    .unwrap();
    assert_eq!(report.deleted, [paths[1].clone()]);
    assert_eq!(report.kept.len(), 1);
    assert_eq!(report.kept[0].0, paths[2]);
    assert_eq!(fixture.read("c.md"), "剛剛改過\n");
}

#[test]
fn an_original_the_system_destroyed_is_reported() {
    let (fixture, paths, plan) = planned("merge-destroyed");
    let report = execute(&fixture.registry, &plan, |path| {
        fs::remove_file(path).unwrap();
        Err(RecycleError::Destroyed)
    })
    .unwrap();
    assert_eq!(report.destroyed, paths[1..]);
    assert_eq!(report.deleted, paths[1..]);
    assert_eq!(report.kept, []);
    assert_eq!(moved_to(&fixture, &paths[1], B), Some(paths[0].clone()));
}
