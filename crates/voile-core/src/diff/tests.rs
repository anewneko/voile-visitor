use std::fs;

use super::{Diff, DiffError, Hunk, Merge, Segment, Side};

fn hunks(diff: &Diff) -> Vec<&Hunk> {
    diff.hunks().collect()
}

fn marked<'a>(text: &'a str, marks: &[crate::document::SourceRange]) -> Vec<&'a str> {
    marks.iter().map(|range| &text[range.to_range()]).collect()
}

#[test]
fn identical_texts_have_no_hunks_and_merge_to_mine() {
    let diff = Diff::new("# 標題\n\n段落\n", "# 標題\n\n段落\n");
    assert_eq!(diff.hunk_count(), 0);
    assert_eq!(diff.segments().len(), 1);
    assert_eq!(diff.merged(&[]).as_deref(), Some("# 標題\n\n段落\n"));
}

#[test]
fn empty_texts_merge_to_empty() {
    let diff = Diff::new("", "");
    assert_eq!(diff.segments(), []);
    assert_eq!(diff.merged(&[]).as_deref(), Some(""));
}

#[test]
fn a_changed_line_becomes_one_hunk_between_same_lines() {
    let diff = Diff::new("一\n二\n三\n", "一\n貳\n三\n");
    let kinds: Vec<bool> = diff
        .segments()
        .iter()
        .map(|segment| matches!(segment, Segment::Changed(_)))
        .collect();
    assert_eq!(kinds, [false, true, false]);
    let hunk = hunks(&diff)[0];
    assert_eq!((hunk.mine.text.as_str(), hunk.mine.lines), ("二", 1));
    assert_eq!((hunk.theirs.text.as_str(), hunk.theirs.lines), ("貳", 1));
    assert_eq!(diff.merged(&[Side::Mine]).as_deref(), Some("一\n二\n三\n"));
    assert_eq!(
        diff.merged(&[Side::Theirs]).as_deref(),
        Some("一\n貳\n三\n")
    );
}

#[test]
fn separate_paragraphs_become_separate_hunks() {
    let mine = "# 標題\n\n第一段，我改的。\n\n中間不變。\n\n第三段。\n";
    let theirs = "# 標題\n\n第一段。\n\n中間不變。\n\n第三段，AI 改的。\n";
    let diff = Diff::new(mine, theirs);
    assert_eq!(diff.hunk_count(), 2);
    assert_eq!(
        diff.merged(&[Side::Mine, Side::Theirs]).as_deref(),
        Some("# 標題\n\n第一段，我改的。\n\n中間不變。\n\n第三段，AI 改的。\n")
    );
}

#[test]
fn chinese_differences_are_marked_by_character() {
    let diff = Diff::new("今天天氣很好，適合散步。\n", "今天天氣很差，適合散步。\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(marked(&hunk.mine.text, &hunk.mine.marks), ["好"]);
    assert_eq!(marked(&hunk.theirs.text, &hunk.theirs.marks), ["差"]);
}

#[test]
fn chinese_insertions_mark_only_the_inserted_characters() {
    let diff = Diff::new("我們明天去台北。\n", "我們明天早上去台北。\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(hunk.mine.marks, []);
    assert_eq!(marked(&hunk.theirs.text, &hunk.theirs.marks), ["早上"]);
}

#[test]
fn latin_differences_are_marked_by_word() {
    let diff = Diff::new("the quick brown fox\n", "the slow brown fox\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(marked(&hunk.mine.text, &hunk.mine.marks), ["quick"]);
    assert_eq!(marked(&hunk.theirs.text, &hunk.theirs.marks), ["slow"]);
}

#[test]
fn a_single_shared_character_between_changes_is_marked_too() {
    let diff = Diff::new("前文。甲乙丙。後文。\n", "前文。丁乙戊。後文。\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(marked(&hunk.mine.text, &hunk.mine.marks), ["甲乙丙"]);
    assert_eq!(marked(&hunk.theirs.text, &hunk.theirs.marks), ["丁乙戊"]);
}

#[test]
fn mostly_different_lines_are_marked_whole() {
    let diff = Diff::new("完全不一樣的句子\n", "另一段毫無關係的文字\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(
        marked(&hunk.mine.text, &hunk.mine.marks),
        ["完全不一樣的句子"]
    );
    assert_eq!(
        marked(&hunk.theirs.text, &hunk.theirs.marks),
        ["另一段毫無關係的文字"]
    );
}

#[test]
fn one_sided_hunks_have_an_empty_side() {
    let diff = Diff::new("一\n三\n", "一\n二\n三\n");
    let hunk = hunks(&diff)[0];
    assert_eq!((hunk.mine.text.as_str(), hunk.mine.lines), ("", 0));
    assert_eq!(hunk.mine.marks, []);
    assert_eq!(marked(&hunk.theirs.text, &hunk.theirs.marks), ["二"]);
    assert_eq!(diff.merged(&[Side::Mine]).as_deref(), Some("一\n三\n"));
    assert_eq!(
        diff.merged(&[Side::Theirs]).as_deref(),
        Some("一\n二\n三\n")
    );
}

#[test]
fn line_endings_are_ignored_when_comparing() {
    let diff = Diff::new("一\r\n二\r\n", "一\n二\n");
    assert_eq!(diff.hunk_count(), 0);
    assert_eq!(diff.merged(&[]).as_deref(), Some("一\r\n二\r\n"));
}

#[test]
fn taken_lines_follow_my_line_endings() {
    let diff = Diff::new("一\r\n二\r\n三\r\n", "一\n貳\n參\n三\n");
    assert_eq!(hunks(&diff)[0].theirs.text, "貳\n參");
    assert_eq!(
        diff.merged(&[Side::Theirs]).as_deref(),
        Some("一\r\n貳\r\n參\r\n三\r\n")
    );
}

#[test]
fn lines_after_a_last_line_without_newline_get_one() {
    let diff = Diff::new("一", "一\n二\n");
    assert_eq!(diff.merged(&[Side::Mine]).as_deref(), Some("一"));
    assert_eq!(diff.merged(&[Side::Theirs]).as_deref(), Some("一\n二\n"));
}

#[test]
fn unchanged_bytes_are_kept_exactly() {
    let mine = "\u{feff}# 標題  \r\n\r\n  縮排\t段落\r\n結尾無換行";
    let theirs = "\u{feff}# 標題  \n\n  縮排\t段落\n新的結尾";
    let diff = Diff::new(mine, theirs);
    assert_eq!(diff.merged(&[Side::Mine]).as_deref(), Some(mine));
    assert_eq!(
        diff.merged(&[Side::Theirs]).as_deref(),
        Some("\u{feff}# 標題  \r\n\r\n  縮排\t段落\r\n新的結尾")
    );
}

#[test]
fn wrong_number_of_choices_gives_no_result() {
    let diff = Diff::new("一\n", "二\n");
    assert_eq!(diff.merged(&[]), None);
    assert_eq!(diff.merged(&[Side::Mine, Side::Theirs]), None);
}

#[test]
fn merge_has_a_result_only_when_every_hunk_is_chosen() {
    let mut merge = Merge::new(Diff::new("甲\n同\n乙\n", "丙\n同\n丁\n"));
    assert_eq!((merge.chosen(), merge.is_complete()), (0, false));
    merge.choose(0, Side::Theirs);
    assert_eq!(merge.choice(0), Some(Side::Theirs));
    assert_eq!(merge.choice(1), None);
    assert_eq!(merge.result(), None);
    merge.choose(1, Side::Mine);
    merge.choose(7, Side::Mine);
    assert!(merge.is_complete());
    assert_eq!(merge.result().as_deref(), Some("丙\n同\n乙\n"));
    merge.choose_all(Side::Theirs);
    assert_eq!(merge.result().as_deref(), Some("丙\n同\n丁\n"));
}

#[test]
fn merge_without_differences_is_complete() {
    let merge = Merge::new(Diff::new("同\n", "同\n"));
    assert!(merge.is_complete());
    assert_eq!(merge.result().as_deref(), Some("同\n"));
}

#[test]
fn compares_against_the_file_on_disk() {
    let dir = std::env::temp_dir().join(format!("voile-diff-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.md");
    fs::write(&path, "檔案\n").unwrap();
    let diff = Diff::against_file("我的\n", &path).unwrap();
    assert_eq!((diff.mine(), diff.theirs()), ("我的\n", "檔案\n"));
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(
        Diff::against_file("我的\n", &path),
        Err(DiffError::InvalidUtf8 { .. })
    ));
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        Diff::against_file("我的\n", &path),
        Err(DiffError::Read { .. })
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_inserted_sentence_is_marked_up_to_its_punctuation() {
    let diff = Diff::new(
        "這份文件用來測試。\n",
        "這一句是我加的，這份文件用來測試。\n",
    );
    let hunk = hunks(&diff)[0];
    assert_eq!(
        marked(&hunk.theirs.text, &hunk.theirs.marks),
        ["這一句是我加的，"]
    );
}

#[test]
fn an_appended_sentence_is_marked_after_the_previous_one() {
    let diff = Diff::new("第一句。結尾\n", "第一句。第二句。結尾\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(marked(&hunk.theirs.text, &hunk.theirs.marks), ["第二句。"]);
    let diff = Diff::new("一句。另一句。\n", "一句。\n");
    let hunk = hunks(&diff)[0];
    assert_eq!(marked(&hunk.mine.text, &hunk.mine.marks), ["另一句。"]);
}
