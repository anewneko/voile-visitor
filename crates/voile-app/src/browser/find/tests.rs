use super::{FindBar, prefill};
use crate::render::MarkTarget;

fn hits(spots: &[(usize, usize)]) -> Vec<MarkTarget> {
    spots
        .iter()
        .map(|&(block, nth)| MarkTarget { block, nth })
        .collect()
}

fn bar(query: &str, spots: &[(usize, usize)]) -> FindBar {
    FindBar {
        open: true,
        query: query.to_owned(),
        hits: hits(spots),
        ..FindBar::default()
    }
}

#[test]
fn restart_picks_the_first_hit_at_or_after_the_block_and_wraps() {
    let mut find = bar("詞", &[(1, 0), (3, 0), (3, 1), (7, 0)]);
    find.restart(2);
    assert_eq!(find.current_target(), Some(MarkTarget { block: 3, nth: 0 }));
    find.restart(8);
    assert_eq!(find.position(), Some(0));
}

#[test]
fn step_wraps_in_both_directions() {
    let mut find = bar("詞", &[(0, 0), (2, 0), (4, 0)]);
    find.restart(0);
    assert!(find.step(false));
    assert_eq!(find.position(), Some(2));
    assert!(find.step(true));
    assert_eq!(find.position(), Some(0));
    assert!(find.step(true));
    assert_eq!(find.label().as_deref(), Some("第 2／3 處"));
}

#[test]
fn step_without_hits_does_nothing() {
    let mut find = bar("詞", &[]);
    assert!(!find.step(true));
    assert_eq!(find.position(), None);
    assert_eq!(find.label().as_deref(), Some("找不到"));
    assert_eq!(bar("", &[]).label(), None);
}

#[test]
fn keep_near_stays_at_the_same_place_after_the_hits_change() {
    let mut find = bar("詞", &[(0, 0), (5, 0), (5, 1), (9, 0)]);
    find.restart(5);
    assert!(find.step(true));
    let near = find.current_target();
    find.keep_near(hits(&[(0, 0), (1, 0), (5, 0), (5, 1), (9, 0)]), near);
    assert_eq!(find.current_target(), Some(MarkTarget { block: 5, nth: 1 }));
    find.keep_near(hits(&[(0, 0), (2, 0)]), find.current_target());
    assert_eq!(find.current_target(), Some(MarkTarget { block: 2, nth: 0 }));
    find.keep_near(Vec::new(), find.current_target());
    assert_eq!(find.position(), None);
}

#[test]
fn span_counts_the_hits_in_the_current_block() {
    let mut find = bar("詞", &[(1, 0), (4, 0), (4, 1), (4, 2)]);
    find.restart(4);
    assert!(find.step(true));
    assert_eq!(find.span(), Some((4, 1, 3)));
}

#[test]
fn prefill_takes_only_short_single_line_text() {
    assert_eq!(prefill("  關鍵字 ").as_deref(), Some("關鍵字"));
    assert_eq!(prefill("兩行\n文字"), None);
    assert_eq!(prefill("格子\t格子"), None);
    assert_eq!(prefill("   "), None);
    assert_eq!(prefill(&"字".repeat(101)), None);
    assert!(prefill(&"字".repeat(100)).is_some());
}

#[test]
fn terms_keep_the_whole_query_as_one_term() {
    assert_eq!(bar("a b", &[]).terms(), ["a b".to_owned()]);
    assert_eq!(bar("", &[]).terms(), Vec::<String>::new());
}
