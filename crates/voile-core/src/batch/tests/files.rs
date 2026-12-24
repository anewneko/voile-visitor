use std::fs;

use super::super::{SkipReason, apply_replace, preview_replace};
use super::{TempDir, read};
use crate::draft::ContentHash;

#[test]
fn preview_counts_matches_outside_frontmatter() {
    let dir = TempDir::new("preview");
    let a = dir.write("a.md", "---\ntitle: 貓\n---\n貓 貓\n\n一隻貓\n");
    let b = dir.write("b.md", "狗\n");
    let gone = dir.path("gone.md");
    let preview = preview_replace(&[a.clone(), b.clone(), gone.clone()], "貓", "狗").unwrap();
    assert_eq!(preview.documents.len(), 2);
    assert_eq!(preview.documents[0].count, 3);
    assert_eq!(preview.documents[0].excerpts.len(), 3);
    assert_eq!(preview.documents[0].excerpts[2].before, "一隻");
    assert_eq!(preview.documents[0].base, ContentHash::of(read(&a)));
    assert_eq!(preview.documents[1].count, 0);
    assert_eq!(preview.skipped[0].path, gone);
    assert_eq!(preview.skipped[0].reason, SkipReason::Missing);
}

#[test]
fn applies_previewed_documents_keeping_crlf_and_bom() {
    let dir = TempDir::new("apply");
    let a = dir.write("a.md", "\u{feff}---\r\ntags: [貓]\r\n---\r\n貓\r\n貓\r\n");
    let b = dir.write("b.md", "沒有\n");
    let preview = preview_replace(&[a.clone(), b.clone()], "貓", "狗").unwrap();
    let targets: Vec<_> = preview
        .documents
        .iter()
        .map(|document| (document.path.clone(), document.base))
        .collect();
    let report = apply_replace(&targets, "貓", "狗").unwrap();
    assert_eq!(report.changed, vec![a.clone()]);
    assert_eq!(report.unchanged, vec![b.clone()]);
    assert_eq!(report.occurrences, 2);
    assert_eq!(read(&a), "\u{feff}---\r\ntags: [貓]\r\n---\r\n狗\r\n狗\r\n");
}

#[test]
fn skips_documents_changed_after_preview() {
    let dir = TempDir::new("changed");
    let a = dir.write("a.md", "貓\n");
    let preview = preview_replace(std::slice::from_ref(&a), "貓", "狗").unwrap();
    fs::write(&a, "貓貓\n").unwrap();
    let report = apply_replace(&[(a.clone(), preview.documents[0].base)], "貓", "狗").unwrap();
    assert_eq!(report.changed, Vec::<std::path::PathBuf>::new());
    assert_eq!(report.skipped[0].reason, SkipReason::Changed);
    assert_eq!(read(&a), "貓貓\n");
}

#[test]
fn skips_unreadable_and_non_utf8_documents() {
    let dir = TempDir::new("unreadable");
    let bad = dir.write("bad.md", [0xff, 0xfe, 0x00]);
    let gone = dir.path("gone.md");
    let hash = ContentHash::of(b"x");
    let report = apply_replace(&[(bad, hash), (gone, hash)], "貓", "狗").unwrap();
    assert!(
        matches!(&report.skipped[0].reason, SkipReason::Failed(reason) if reason.to_string().contains("UTF-8"))
    );
    assert_eq!(report.skipped[1].reason, SkipReason::Missing);
}
