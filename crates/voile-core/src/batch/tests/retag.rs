use super::super::{BatchReport, SkipReason, TagChange, apply_tags};
use super::{TempDir, read, tags};
use crate::tags::TagError;

#[test]
fn adds_tags_to_every_document_and_reports_unchanged() {
    let dir = TempDir::new("add");
    let a = dir.write("a.md", "# 甲\n");
    let b = dir.write("b.md", "---\ntags: [rust]\n---\n# 乙\n");
    let report = apply_tags(&[a.clone(), b.clone()], &TagChange::Add(tags(&["Rust"]))).unwrap();
    assert_eq!(report.changed, vec![a.clone()]);
    assert_eq!(report.unchanged, vec![b.clone()]);
    assert_eq!(report.skipped, Vec::new());
    assert_eq!(read(&a), "---\ntags: [Rust]\n---\n# 甲\n");
    assert_eq!(read(&b), "---\ntags: [rust]\n---\n# 乙\n");
}

#[test]
fn removes_tags_and_drops_empty_frontmatter() {
    let dir = TempDir::new("remove");
    let a = dir.write("a.md", "---\ntags: [a, b]\n---\n甲\n");
    let b = dir.write("b.md", "---\r\ntags:\r\n  - a\r\n---\r\n乙\r\n");
    let report = apply_tags(&[a.clone(), b.clone()], &TagChange::Remove(tags(&["a"]))).unwrap();
    assert_eq!(report.changed.len(), 2);
    assert_eq!(read(&a), "---\ntags: [b]\n---\n甲\n");
    assert_eq!(read(&b), "乙\r\n");
}

#[test]
fn archives_and_unarchives_keeping_bom() {
    let dir = TempDir::new("archive");
    let a = dir.write("a.md", "\u{feff}# 甲\r\n");
    let report = apply_tags(std::slice::from_ref(&a), &TagChange::Archive).unwrap();
    assert_eq!(report.changed, vec![a.clone()]);
    assert_eq!(read(&a), "\u{feff}---\r\narchived: true\r\n---\r\n# 甲\r\n");
    let again = apply_tags(std::slice::from_ref(&a), &TagChange::Archive).unwrap();
    assert_eq!(again.unchanged, vec![a.clone()]);
    apply_tags(std::slice::from_ref(&a), &TagChange::Unarchive).unwrap();
    assert_eq!(read(&a), "\u{feff}# 甲\r\n");
}

#[test]
fn skips_failures_without_stopping_the_rest() {
    let dir = TempDir::new("skip");
    let toml = dir.write("toml.md", "+++\ntitle = \"x\"\n+++\n甲\n");
    let gone = dir.path("gone.md");
    let fine = dir.write("fine.md", "乙\n");
    let paths = [toml.clone(), gone.clone(), fine.clone()];
    let report = apply_tags(&paths, &TagChange::Add(tags(&["x"]))).unwrap();
    assert_eq!(report.changed, vec![fine]);
    assert_eq!(report.skipped.len(), 2);
    assert_eq!(report.skipped[0].path, toml);
    assert!(
        matches!(&report.skipped[0].reason, SkipReason::Failed(reason) if reason.to_string().contains("TOML"))
    );
    assert_eq!(report.skipped[1].path, gone);
    assert_eq!(report.skipped[1].reason, SkipReason::Missing);
    assert_eq!(read(&toml), "+++\ntitle = \"x\"\n+++\n甲\n");
}

#[test]
fn invalid_tags_stop_the_whole_batch() {
    let dir = TempDir::new("invalid");
    let a = dir.write("a.md", "甲\n");
    let result = apply_tags(std::slice::from_ref(&a), &TagChange::Add(tags(&["  #  "])));
    assert!(matches!(result, Err(TagError::InvalidTag { .. })));
    assert!(matches!(
        apply_tags(std::slice::from_ref(&a), &TagChange::Remove(Vec::new())),
        Err(TagError::NoTags)
    ));
    assert_eq!(read(&a), "甲\n");
}

#[test]
fn report_records_caller_skips() {
    let mut report = BatchReport::default();
    report.skip("a.md".into(), SkipReason::Unsaved);
    assert_eq!(
        report.skipped[0].reason.to_string(),
        "有未存的變更或草稿，請先儲存或捨棄"
    );
}
