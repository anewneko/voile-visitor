use std::collections::HashSet;

use super::texts;
use crate::document::{Block, BlockId, Document, SourceRange};

fn ids(document: &Document) -> Vec<BlockId> {
    document.blocks().iter().map(Block::id).collect()
}

#[test]
fn ids_are_unique_even_for_identical_blocks() {
    let document = Document::new("---\n\n---\n\n段落\n\n段落\n");
    let unique: HashSet<_> = ids(&document).into_iter().collect();
    assert_eq!(unique.len(), document.blocks().len());
}

#[test]
fn unchanged_blocks_keep_ids_when_one_block_is_edited() {
    let mut document = Document::new("# 標題\n\n一\n\n二\n\n三\n");
    let before = ids(&document);
    document.replace_block(before[2], "二改寫，變長了").unwrap();
    assert_eq!(ids(&document), before);
    assert_eq!(texts(&document)[2], "二改寫，變長了");
}

#[test]
fn split_block_keeps_id_on_first_part() {
    let mut document = Document::new("一\n\n二\n\n三\n");
    let before = ids(&document);
    document
        .replace_block(before[1], "二甲\n\n二乙\n\n二丙")
        .unwrap();
    let after = ids(&document);
    assert_eq!(after.len(), 5);
    assert_eq!(
        [after[0], after[1], after[4]],
        [before[0], before[1], before[2]]
    );
    assert!(!before.contains(&after[2]) && !before.contains(&after[3]));
    assert_ne!(after[2], after[3]);
}

#[test]
fn merged_blocks_keep_id_of_first_block() {
    let mut document = Document::new("一\n\n二\n\n三\n\n四\n");
    let before = ids(&document);
    let second = document.blocks()[1].range();
    let third = document.blocks()[2].range();
    document
        .replace_range(SourceRange::new(second.end, third.start), "\n")
        .unwrap();
    assert_eq!(texts(&document), ["一", "二\n三", "四"]);
    assert_eq!(ids(&document), [before[0], before[1], before[3]]);
}

#[test]
fn inserting_a_block_keeps_ids_of_neighbours() {
    let mut document = Document::new("一\n\n二\n");
    let before = ids(&document);
    let end = document.blocks()[0].range().end;
    document
        .replace_range(SourceRange::new(end, end), "\n\n新增")
        .unwrap();
    let after = ids(&document);
    assert_eq!(texts(&document), ["一", "新增", "二"]);
    assert_eq!([after[0], after[2]], [before[0], before[1]]);
    assert!(!before.contains(&after[1]));
}

#[test]
fn deleted_block_id_is_never_reused() {
    let mut document = Document::new("一\n\n二\n");
    let before = ids(&document);
    document.replace_block(before[1], "").unwrap();
    let end = document.blocks()[0].range().end;
    document
        .replace_range(SourceRange::new(end, end), "\n\n二")
        .unwrap();
    let after = ids(&document);
    assert_eq!(after[0], before[0]);
    assert!(!before.contains(&after[1]));
}

#[test]
fn reload_with_scattered_changes_keeps_unchanged_block_ids() {
    let mut document = Document::new("# 標題\n\n一\n\n二\n\n三\n\n四\n\n五\n");
    let before = ids(&document);
    document.set_source("# 標題\n\n一改\n\n二\n\n三\n\n四改\n\n五\n".to_owned());
    assert_eq!(ids(&document), before);

    document.set_source("# 標題\n\n一改\n\n二\n\n插入\n\n三\n\n五\n".to_owned());
    let after = ids(&document);
    assert_eq!(
        texts(&document),
        ["# 標題", "一改", "二", "插入", "三", "五"]
    );
    assert_eq!(
        [after[0], after[1], after[2], after[4], after[5]],
        [before[0], before[1], before[2], before[3], before[5]]
    );
    assert!(!before.contains(&after[3]));
}

#[test]
fn swallowed_blocks_get_new_ids_after_fence_closes() {
    let mut document = Document::new("段落\n\n# 標題\n\n尾\n");
    let before = ids(&document);
    document.replace_block(before[0], "```").unwrap();
    let fenced = ids(&document);
    assert_eq!(fenced, [before[0]]);

    let text = document
        .block_text(fenced[0])
        .unwrap()
        .replace("```\n", "段落\n");
    document.replace_block(fenced[0], &text).unwrap();
    let after = ids(&document);
    assert_eq!(after[0], before[0]);
    assert!(!before.contains(&after[1]) && !before.contains(&after[2]));
}

#[test]
fn block_and_index_lookups_follow_ids() {
    let mut document = Document::new("一\n\n二\n\n三\n");
    let third = document.blocks()[2].id();
    let first = document.blocks()[0].id();
    document.replace_block(first, "新\n\n增").unwrap();
    assert_eq!(document.index_of(third), Some(3));
    assert_eq!(document.block_text(third), Some("三"));
    assert_eq!(document.block(third).map(Block::id), Some(third));
}
