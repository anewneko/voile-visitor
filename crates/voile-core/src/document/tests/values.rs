use std::borrow::Cow;

use crate::document::{Document, LineEnding, SourceRange};

#[test]
fn source_range_basics() {
    let range = SourceRange::new(5, 2);
    assert_eq!(range, SourceRange { start: 2, end: 5 });
    assert_eq!(range.len(), 3);
    assert!(!range.is_empty() && SourceRange::new(4, 4).is_empty());
    assert!(range.contains(2) && range.contains(4) && !range.contains(5));
    assert!(range.overlaps(SourceRange::new(4, 9)));
    assert!(!range.overlaps(SourceRange::new(5, 9)));
    assert_eq!(range.to_range(), 2..5);
    assert_eq!(SourceRange::from(2..5), range);
    assert_eq!(std::ops::Range::from(range), 2..5);
}

#[test]
fn detects_dominant_line_ending() {
    assert_eq!(LineEnding::detect(""), LineEnding::Lf);
    assert_eq!(LineEnding::detect("單行"), LineEnding::Lf);
    assert_eq!(LineEnding::detect("a\nb\n"), LineEnding::Lf);
    assert_eq!(LineEnding::detect("a\r\nb\r\n"), LineEnding::CrLf);
    assert_eq!(LineEnding::detect("a\r\nb\r\nc\n"), LineEnding::CrLf);
    assert_eq!(LineEnding::detect("a\r\nb\nc\n"), LineEnding::Lf);
    assert_eq!(LineEnding::detect("\n"), LineEnding::Lf);
    assert_eq!(LineEnding::detect("\r\n"), LineEnding::CrLf);
}

#[test]
fn normalizes_line_endings_to_target() {
    assert_eq!(
        LineEnding::CrLf.normalize("一\n二\r\n三\n"),
        "一\r\n二\r\n三\r\n"
    );
    assert_eq!(LineEnding::Lf.normalize("一\r\n二\n三\r\n"), "一\n二\n三\n");
    assert_eq!(LineEnding::CrLf.normalize("單獨\r不動\n"), "單獨\r不動\r\n");
    assert!(matches!(
        LineEnding::Lf.normalize("一\n二"),
        Cow::Borrowed(_)
    ));
    assert!(matches!(
        LineEnding::CrLf.normalize("一\r\n二"),
        Cow::Borrowed(_)
    ));
    assert_eq!(LineEnding::CrLf.as_str(), "\r\n");
    assert_eq!(LineEnding::Lf.as_str(), "\n");
}

#[test]
fn document_reports_its_line_ending_and_updates_after_edit() {
    let mut document = Document::new("一\r\n\r\n二\r\n");
    assert_eq!(document.line_ending(), LineEnding::CrLf);
    document.set_source("一\n\n二\n".to_owned());
    assert_eq!(document.line_ending(), LineEnding::Lf);
}
