use crate::document::Document;
use crate::link::ScrollPosition;
use crate::session::{CursorPlace, Located, Place, ViewPlace};

const ORIGINAL: &str = "前言\n\n# 第一章\n\n甲段\n\n乙段\n\n丙段\n\n# 第二章\n\n丁段\n\n戊段\n";

fn index_of(document: &Document, text: &str) -> usize {
    document
        .blocks()
        .iter()
        .position(|block| &document.source()[block.range().to_range()] == text)
        .unwrap()
}

#[test]
fn records_the_section_and_distance_from_its_heading() {
    let document = Document::new(ORIGINAL);
    let place = Place::capture(&document, index_of(&document, "丙段")).unwrap();
    assert_eq!(place.block, 4);
    assert_eq!(place.anchor.as_deref(), Some("第一章"));
    assert_eq!(place.from_anchor, 3);
    assert!(place.fingerprint.is_some());

    let heading = Place::capture(&document, index_of(&document, "# 第二章")).unwrap();
    assert_eq!(heading.anchor.as_deref(), Some("第二章"));
    assert_eq!(heading.from_anchor, 0);

    let before = Place::capture(&document, 0).unwrap();
    assert_eq!(before.anchor, None);
    assert_eq!(before.from_anchor, 0);
}

#[test]
fn out_of_range_blocks_and_empty_documents_have_no_place() {
    let document = Document::new(ORIGINAL);
    assert_eq!(Place::capture(&document, 99), None);
    let empty = Document::new("");
    assert_eq!(Place::capture(&empty, 0), None);
    let place = Place::capture(&document, 1).unwrap();
    assert_eq!(place.locate(&empty), None);
}

#[test]
fn unchanged_documents_find_the_same_block() {
    let document = Document::new(ORIGINAL);
    for block in 0..document.blocks().len() {
        let place = Place::capture(&document, block).unwrap();
        assert_eq!(place.locate(&document), Some(Located { block, same: true }));
    }
}

#[test]
fn finds_the_block_after_text_is_inserted_above_it() {
    let document = Document::new(ORIGINAL);
    let place = Place::capture(&document, index_of(&document, "丁段")).unwrap();
    let edited = Document::new(ORIGINAL.replace("甲段\n", "新增一段\n\n再一段\n\n甲段\n"));
    let located = place.locate(&edited).unwrap();
    assert_eq!(located.block, index_of(&edited, "丁段"));
    assert!(located.same);
}

#[test]
fn finds_the_block_after_text_above_it_is_removed() {
    let document = Document::new(ORIGINAL);
    let place = Place::capture(&document, index_of(&document, "戊段")).unwrap();
    let edited = Document::new(ORIGINAL.replace("前言\n\n", "").replace("乙段\n\n", ""));
    let located = place.locate(&edited).unwrap();
    assert_eq!(located.block, index_of(&edited, "戊段"));
    assert!(located.same);
}

#[test]
fn an_edited_block_falls_back_to_the_same_spot_in_its_section() {
    let document = Document::new(ORIGINAL);
    let place = Place::capture(&document, index_of(&document, "丁段")).unwrap();
    let edited = Document::new(
        ORIGINAL
            .replace("前言\n\n", "前言\n\n多了\n\n很多\n\n段落\n\n")
            .replace("丁段", "丁段（改寫過）"),
    );
    let located = place.locate(&edited).unwrap();
    assert_eq!(located.block, index_of(&edited, "丁段（改寫過）"));
    assert!(!located.same);
}

#[test]
fn a_shrunken_section_stays_inside_it() {
    let document = Document::new(ORIGINAL);
    let place = Place::capture(&document, index_of(&document, "丙段")).unwrap();
    let edited = Document::new("# 第一章\n\n只剩一段\n\n# 第二章\n\n丁段\n");
    let located = place.locate(&edited).unwrap();
    assert_eq!(located.block, index_of(&edited, "只剩一段"));
    assert!(!located.same);
}

#[test]
fn without_the_heading_the_original_index_is_used_and_clamped() {
    let document = Document::new(ORIGINAL);
    let place = Place::capture(&document, index_of(&document, "戊段")).unwrap();
    let shorter = Document::new("完全不同\n\n的內容\n");
    assert_eq!(
        place.locate(&shorter),
        Some(Located {
            block: 1,
            same: false
        })
    );
}

#[test]
fn repeated_blocks_pick_the_one_nearest_the_expected_spot() {
    let source = "# 甲\n\n---\n\n# 乙\n\n段落\n\n---\n\n# 丙\n\n---\n";
    let document = Document::new(source);
    let rule_in_b = 4;
    assert_eq!(document.blocks()[rule_in_b].range().to_range().len(), 3);
    let place = Place::capture(&document, rule_in_b).unwrap();
    let edited = Document::new(format!("前面多一段\n\n{source}"));
    let located = place.locate(&edited).unwrap();
    assert_eq!(
        located,
        Located {
            block: 5,
            same: true
        }
    );
}

#[test]
fn view_places_keep_the_offset_only_when_the_block_is_unchanged() {
    let document = Document::new(ORIGINAL);
    let position = ScrollPosition {
        block: index_of(&document, "乙段"),
        within: 12.5,
    };
    let view = ViewPlace::capture(&document, position).unwrap();
    assert_eq!(view.locate(&document), Some(position));

    let moved = Document::new(format!("新的開頭\n\n{ORIGINAL}"));
    assert_eq!(
        view.locate(&moved),
        Some(ScrollPosition {
            block: index_of(&moved, "乙段"),
            within: 12.5
        })
    );

    let rewritten = Document::new(ORIGINAL.replace("乙段", "乙段改寫"));
    assert_eq!(
        view.locate(&rewritten),
        Some(ScrollPosition {
            block: index_of(&rewritten, "乙段改寫"),
            within: 0.0
        })
    );
}

#[test]
fn view_places_drop_non_finite_offsets() {
    let document = Document::new(ORIGINAL);
    let view = ViewPlace::capture(
        &document,
        ScrollPosition {
            block: 1,
            within: f32::NAN,
        },
    )
    .unwrap();
    assert!(view.within.abs() < f32::EPSILON);
}

#[test]
fn cursor_places_survive_moves_and_reset_on_edits() {
    let document = Document::new(ORIGINAL);
    let start = document.blocks()[index_of(&document, "丙段")].range().start;
    let cursor = start + "丙".len();
    let place = CursorPlace::capture(&document, cursor).unwrap();
    assert_eq!(place.offset, "丙".len());
    assert_eq!(place.locate(&document), Some(cursor));

    let moved = Document::new(format!("新的開頭\n\n{ORIGINAL}"));
    let moved_start = moved.blocks()[index_of(&moved, "丙段")].range().start;
    assert_eq!(place.locate(&moved), Some(moved_start + "丙".len()));

    let rewritten = Document::new(ORIGINAL.replace("丙段", "丙段改寫"));
    let rewritten_start = rewritten.blocks()[index_of(&rewritten, "丙段改寫")]
        .range()
        .start;
    assert_eq!(place.locate(&rewritten), Some(rewritten_start));
}

#[test]
fn cursors_between_blocks_belong_to_the_previous_block_and_are_clamped() {
    let document = Document::new(ORIGINAL);
    let range = document.blocks()[index_of(&document, "甲段")].range();
    let place = CursorPlace::capture(&document, range.end + 1).unwrap();
    assert_eq!(place.place.block, index_of(&document, "甲段"));
    assert_eq!(place.locate(&document), Some(range.end));
    assert_eq!(place.locate_exactly(&document), Some(range.end + 1));
}

#[test]
fn cursors_on_trailing_blank_lines_come_back_to_the_same_line() {
    let document = Document::new("甲\r\n\r\n乙\r\n\r\n");
    let end = document.source().len();
    let place = CursorPlace::capture(&document, end).unwrap();
    assert_eq!(place.locate_exactly(&document), Some(end));
    let shorter = Document::new("甲\r\n\r\n乙\r\n");
    let place = place.locate_exactly(&shorter);
    assert_eq!(place, Some(shorter.source().len()));
}

#[test]
fn cursor_offsets_land_on_character_boundaries() {
    let document = Document::new(ORIGINAL);
    let range = document.blocks()[index_of(&document, "甲段")].range();
    let mut place = CursorPlace::capture(&document, range.start).unwrap();
    place.offset = 1;
    assert_eq!(place.locate(&document), Some(range.start));
}

#[test]
fn places_round_trip_through_json() {
    let document = Document::new(ORIGINAL);
    let view = ViewPlace::capture(
        &document,
        ScrollPosition {
            block: 6,
            within: 3.0,
        },
    )
    .unwrap();
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("\"anchor\":\"第二章\""), "{json}");
    assert_eq!(serde_json::from_str::<ViewPlace>(&json).unwrap(), view);
    let cursor = CursorPlace::capture(&document, 0).unwrap();
    let json = serde_json::to_string(&cursor).unwrap();
    assert!(!json.contains("\"anchor\""), "{json}");
    assert_eq!(serde_json::from_str::<CursorPlace>(&json).unwrap(), cursor);
}
