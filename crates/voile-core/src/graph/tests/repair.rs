use std::fs;
use std::path::PathBuf;

use super::Fixture;
use crate::document::Document;
use crate::graph::{
    BrokenTarget, Candidates, RepairError, RepairPlan, Replacement, broken_links, check,
    plan_repair, repair, repair_options,
};

pub(super) fn missing(fixture: &Fixture, relative: &str) -> BrokenTarget {
    BrokenTarget {
        path: fixture.path(relative),
        heading: None,
    }
}

fn heading(fixture: &Fixture, relative: &str, anchor: &str) -> BrokenTarget {
    BrokenTarget {
        path: fixture.path(relative),
        heading: Some(anchor.to_owned()),
    }
}

fn plan_to(fixture: &Fixture, target: &BrokenTarget, relative: &str) -> RepairPlan {
    let to = Replacement::Document(fixture.path(relative));
    plan_repair(&fixture.registry, target, &to).unwrap()
}

fn left(fixture: &Fixture) -> Vec<(String, String)> {
    broken_links(&fixture.registry, &fixture.entry)
        .unwrap()
        .into_iter()
        .map(|link| (link.relative, link.dest))
        .collect()
}

#[test]
fn a_file_renamed_outside_is_reconnected_everywhere_and_keeps_the_anchors() {
    let fixture = Fixture::new("repair-rename");
    let old = fixture.write("筆記/指南.md", "# 指南\n\n## 安裝\n");
    fixture.write("a.md", "[一](筆記/指南.md) 與 [二](筆記/指南.md#安裝)\n");
    fixture.write("筆記/b.md", "[同層](./指南.md#安裝) [根](/筆記/指南.md)\n");
    fixture.write("c.md", "[別的](a.md)\n");
    fixture.scan();
    assert_eq!(left(&fixture).len(), 0);
    fs::rename(&old, fixture.path("筆記/安裝指南.md")).unwrap();
    fixture.scan();
    assert_eq!(left(&fixture).len(), 4);

    let target = missing(&fixture, "筆記/指南.md");
    let options = repair_options(&fixture.registry, &target).unwrap();
    assert_eq!((options.links, options.anchored), (4, 2));
    let chosen = options.candidates.replacement(0).unwrap();
    assert_eq!(
        chosen,
        Replacement::Document(fixture.path("筆記/安裝指南.md"))
    );
    let plan = plan_repair(&fixture.registry, &target, &chosen).unwrap();
    let edits: Vec<(&str, usize, usize)> = plan
        .edits
        .iter()
        .map(|edit| (edit.relative.as_str(), edit.edit.rewrite.count, edit.lost))
        .collect();
    assert_eq!(edits, [("a.md", 2, 0), ("筆記/b.md", 2, 0)]);
    assert!(fixture.read("a.md").contains("筆記/指南.md"));

    let report = repair(&fixture.registry, &plan).unwrap();
    assert_eq!(report.updated.len(), 2);
    assert!(report.skipped.is_empty() && report.index_problem.is_none());
    assert_eq!(
        fixture.read("a.md"),
        "[一](筆記/安裝指南.md) 與 [二](筆記/安裝指南.md#安裝)\n"
    );
    assert_eq!(
        fixture.read("筆記/b.md"),
        "[同層](./安裝指南.md#安裝) [根](/筆記/安裝指南.md)\n"
    );
    assert_eq!(left(&fixture).len(), 0);
}

#[test]
fn the_page_and_the_list_name_the_same_target() {
    let fixture = Fixture::new("repair-same");
    let page = fixture.write(
        "sub/a.md",
        "# 甲\n\n[一](../沒有.md#節) [二](#不在) [三](/b.md#Old%20Name)\n",
    );
    fixture.write("b.md", "# 乙\n");
    fixture.scan();
    let listed = broken_links(&fixture.registry, &fixture.entry).unwrap();
    let document = Document::open(&page).unwrap();
    let shown = check(&document, &page, &fixture.registry).unwrap();
    assert_eq!(listed, shown);
    let targets: Vec<BrokenTarget> = listed.into_iter().map(|link| link.target).collect();
    assert_eq!(
        targets,
        [
            missing(&fixture, "沒有.md"),
            heading(&fixture, "sub/a.md", "不在"),
            heading(&fixture, "b.md", "Old Name"),
        ]
    );
}

#[test]
fn a_renamed_heading_is_repaired_from_the_similar_ones() {
    let fixture = Fixture::new("repair-heading");
    fixture.write(
        "guide.md",
        "# 指南\n\n[往下](#安裝步驟)\n\n## 安裝的步驟\n\n## 移除\n\n## 購物\n",
    );
    fixture.write("a.md", "[一](guide.md#安裝步驟) [二](guide.md#移除)\n");
    fixture.write("b.md", "[三](guide.md#另一節)\n");
    fixture.scan();
    let target = heading(&fixture, "guide.md", "安裝步驟");
    let options = repair_options(&fixture.registry, &target).unwrap();
    assert!(options.creation.is_none());
    let Candidates::Headings(found) = &options.candidates else {
        panic!("應列出標題");
    };
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].text.as_str(), found[0].level), ("安裝的步驟", 2));
    let chosen = options.candidates.replacement(0).unwrap();
    let plan = plan_repair(&fixture.registry, &target, &chosen).unwrap();
    repair(&fixture.registry, &plan).unwrap();
    assert_eq!(
        fixture.read("a.md"),
        "[一](guide.md#安裝的步驟) [二](guide.md#移除)\n"
    );
    assert!(fixture.read("guide.md").contains("[往下](#安裝的步驟)"));
    assert_eq!(
        left(&fixture),
        [("b.md".to_owned(), "guide.md#另一節".to_owned())]
    );
}

#[test]
fn anchors_missing_in_the_new_document_are_counted() {
    let fixture = Fixture::new("repair-lost");
    fixture.write("new.md", "# 新\n\n## 有\n");
    fixture.write("a.md", "[一](old.md#有) [二](old.md#沒有) [三](old.md)\n");
    fixture.scan();
    let target = missing(&fixture, "old.md");
    let plan = plan_to(&fixture, &target, "new.md");
    assert_eq!(
        (plan.edits[0].edit.rewrite.count, plan.edits[0].lost),
        (3, 1)
    );
    repair(&fixture.registry, &plan).unwrap();
    assert_eq!(
        left(&fixture),
        [("a.md".to_owned(), "new.md#沒有".to_owned())]
    );
}

#[test]
fn same_names_come_first_then_similar_ones_including_archived() {
    let fixture = Fixture::new("repair-order");
    fixture.write("筆記/a.md", "[不見了](舊/會議紀錄.md)\n");
    fixture.write("z/會議紀錄.md", "# 遠的\n");
    fixture.write("筆記/舊/x/會議紀錄.md", "# 近的\n");
    fixture.write("筆記/會議紀錄二.md", "---\narchived: true\n---\n\n# 二\n");
    fixture.write("筆記/購物.md", "# 購物\n");
    fixture.scan();
    let target = missing(&fixture, "筆記/舊/會議紀錄.md");
    let options = repair_options(&fixture.registry, &target).unwrap();
    let Candidates::Documents(found) = &options.candidates else {
        panic!("應列出文件");
    };
    let found: Vec<(&str, bool, bool)> = found
        .iter()
        .map(|found| {
            let document = &found.document;
            (
                document.relative.as_str(),
                found.same_name,
                document.archived,
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("筆記/舊/x/會議紀錄.md", true, false),
            ("z/會議紀錄.md", true, false),
            ("筆記/會議紀錄二.md", false, true),
        ]
    );
}

#[test]
fn long_candidate_lists_say_how_many_were_left_out() {
    let fixture = Fixture::new("repair-many");
    fixture.write("a.md", "[不見了](README.md)\n");
    for index in 0..25 {
        fixture.write(&format!("{index:02}/README.md"), "# 說明\n");
    }
    fixture.scan();
    let options = repair_options(&fixture.registry, &missing(&fixture, "README.md")).unwrap();
    assert_eq!((options.candidates.len(), options.omitted), (20, 5));
}

#[test]
fn a_target_that_exists_or_a_choice_that_vanished_changes_nothing() {
    let fixture = Fixture::new("repair-stale");
    let source = "[一](old.md)\n";
    fixture.write("a.md", source);
    let new: PathBuf = fixture.write("new.md", "# 新\n");
    fixture.scan();
    let target = missing(&fixture, "old.md");
    let plan = plan_to(&fixture, &target, "new.md");
    fs::remove_file(&new).unwrap();
    assert!(matches!(
        repair(&fixture.registry, &plan),
        Err(RepairError::Gone)
    ));
    assert_eq!(fixture.read("a.md"), source);
    fixture.write("old.md", "# 回來了\n");
    assert!(matches!(
        repair_options(&fixture.registry, &target),
        Err(RepairError::NotBroken { .. })
    ));
    fs::remove_file(fixture.path("old.md")).unwrap();
    assert!(matches!(
        repair_options(&fixture.registry, &heading(&fixture, "old.md", "節")),
        Err(RepairError::Changed { .. })
    ));
}
