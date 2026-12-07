use std::fs;
use std::path::{Path, PathBuf};

use voile_core::document::{Block, BlockKind, Document, DocumentError, LineEnding};

const FIXTURES: [&str; 4] = [
    "crlf.md",
    "bom_frontmatter.md",
    "no_trailing_newline.md",
    "mixed_endings.md",
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn opened_files_round_trip_byte_for_byte() {
    for name in FIXTURES {
        let path = fixture(name);
        let bytes = fs::read(&path).unwrap();
        let document = Document::open(&path).unwrap();
        assert_eq!(document.source().as_bytes(), bytes.as_slice(), "{name}");
        assert!(!document.blocks().is_empty(), "{name}");
    }
}

#[test]
fn editing_one_block_in_a_file_keeps_every_other_byte() {
    for name in FIXTURES {
        let path = fixture(name);
        let bytes = fs::read(&path).unwrap();
        let original = Document::open(&path).unwrap();
        for block in original.blocks() {
            let mut document = original.clone();
            let range = block.range();
            let inserted = document.replace_block(block.id(), "新內容").unwrap();
            let edited = document.source().as_bytes();
            assert_eq!(&edited[..range.start], &bytes[..range.start], "{name}");
            assert_eq!(&edited[inserted.end..], &bytes[range.end..], "{name}");
        }
    }
}

#[test]
fn reports_line_ending_of_files() {
    let crlf = Document::open(&fixture("crlf.md")).unwrap();
    assert_eq!(crlf.line_ending(), LineEnding::CrLf);
    let lf = Document::open(&fixture("no_trailing_newline.md")).unwrap();
    assert_eq!(lf.line_ending(), LineEnding::Lf);
}

#[test]
fn bom_and_frontmatter_are_kept_outside_and_inside_blocks() {
    let document = Document::open(&fixture("bom_frontmatter.md")).unwrap();
    assert!(document.source().starts_with('\u{feff}'));
    let kinds: Vec<_> = document.blocks().iter().map(Block::kind).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Frontmatter,
            BlockKind::Heading { level: 1 },
            BlockKind::Paragraph
        ]
    );
    let first = document.blocks()[0].id();
    assert_eq!(
        document.block_text(first),
        Some("---\r\ntitle: 有 BOM\r\n---")
    );
}

#[test]
fn file_without_trailing_newline_keeps_last_block_to_end() {
    let document = Document::open(&fixture("no_trailing_newline.md")).unwrap();
    let last = document.blocks().last().unwrap();
    assert_eq!(last.range().end, document.source().len());
    assert_eq!(document.block_text(last.id()), Some("結尾沒有換行的段落"));
}

#[test]
fn invalid_utf8_is_an_error_not_a_lossy_conversion() {
    let result = Document::open(&fixture("invalid_utf8.md"));
    assert!(matches!(
        result,
        Err(DocumentError::InvalidUtf8 { valid_up_to: 6, .. })
    ));
}

#[test]
fn missing_file_is_a_read_error() {
    let result = Document::open(&fixture("does_not_exist.md"));
    let error = result.unwrap_err();
    assert!(matches!(error, DocumentError::Read { .. }));
    assert!(error.to_string().contains("does_not_exist.md"));
}
