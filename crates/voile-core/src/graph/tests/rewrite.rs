use super::{at, root};
use crate::graph::{rebase, retarget};

fn moved_from_notes(text: &str, to: &str) -> (String, usize) {
    let rewrite = retarget(text, &at("notes/a.md"), Some(&root()), &at("b.md"), &at(to));
    (rewrite.text, rewrite.count)
}

#[test]
fn retarget_updates_relative_links_and_keeps_anchors() {
    let text = "見 [乙](../b.md#第二節) 與 [其他](../c.md)。\n";
    let (new, count) = moved_from_notes(text, "archive/b2.md");
    assert_eq!(
        new,
        "見 [乙](../archive/b2.md#第二節) 與 [其他](../c.md)。\n"
    );
    assert_eq!(count, 1);
}

#[test]
fn retarget_changes_only_the_destination_bytes() {
    let text = "標題\r\n===\r\n\r\n* [x](../b.md \"說明\")\r\n\r\n[ref]: <../b.md>\r\n";
    let (new, count) = moved_from_notes(text, "notes/b.md");
    assert_eq!(
        new,
        "標題\r\n===\r\n\r\n* [x](b.md \"說明\")\r\n\r\n[ref]: <b.md>\r\n"
    );
    assert_eq!(count, 2);
}

#[test]
fn retarget_keeps_the_writing_style() {
    let text = "[a](./../b.md) [b](/b.md) [c](../b.md)\n";
    let (new, _) = moved_from_notes(text, "x/新 檔.md");
    assert_eq!(
        new,
        "[a](<../x/新 檔.md>) [b](</x/新 檔.md>) [c](<../x/新 檔.md>)\n"
    );
    let text = "[a](%2E%2E/b.md) [b](<../b.md>)\n";
    let (new, _) = moved_from_notes(text, "x/新 檔.md");
    assert_eq!(new, "[a](../x/新%20檔.md) [b](<../x/新 檔.md>)\n");
    let text = "[a](../%62.md)\n";
    let (new, _) = moved_from_notes(text, "中文.md");
    assert_eq!(new, "[a](../中文.md)\n");
    let text = "[a](%E4%B8%AD/../../b.md)\n";
    let (new, _) = moved_from_notes(text, "中文.md");
    assert_eq!(new, "[a](../%E4%B8%AD%E6%96%87.md)\n");
}

#[test]
fn retarget_keeps_dot_prefix_and_escapes_awkward_characters() {
    let text = "[a](./b.md)\n";
    let rewrite = retarget(
        text,
        &at("a.md"),
        Some(&root()),
        &at("b.md"),
        &at("c (1.md"),
    );
    assert_eq!(rewrite.text, "[a](<./c (1.md>)\n");
    let rewrite = retarget(
        text,
        &at("a.md"),
        Some(&root()),
        &at("b.md"),
        &at("c#(1.md"),
    );
    assert_eq!(rewrite.text, "[a](./c%23\\(1.md)\n");
    let rewrite = retarget(
        text,
        &at("a.md"),
        Some(&root()),
        &at("b.md"),
        &at("c(1).md"),
    );
    assert_eq!(rewrite.text, "[a](./c(1).md)\n");
}

#[test]
fn retarget_ignores_links_to_other_files_and_external_links() {
    let text = "[a](../c.md) [b](https://x/b.md) [c](#b) [d](b.md)\n";
    let (new, count) = moved_from_notes(text, "z.md");
    assert_eq!(new, text);
    assert_eq!(count, 0);
}

#[cfg(windows)]
#[test]
fn retarget_matches_paths_case_insensitively_on_windows() {
    let text = "[a](../B.MD)\n";
    let (new, count) = moved_from_notes(text, "z.md");
    assert_eq!(new, "[a](../z.md)\n");
    assert_eq!(count, 1);
}

#[test]
fn rebase_fixes_relative_links_of_the_moved_document() {
    let text = "[b](b.md#x) [img](img/p.png) ![圖](img/p.png) [上層](../out.md) [錨](#本節) [根](/c.md) [網](https://e.com)\n";
    let rewrite = rebase(text, &at("a.md"), &at("sub/deep/a.md"), Some(&root()));
    assert_eq!(
        rewrite.text,
        "[b](../../b.md#x) [img](../../img/p.png) ![圖](../../img/p.png) [上層](../../../out.md) [錨](#本節) [根](/c.md) [網](https://e.com)\n"
    );
    assert_eq!(rewrite.count, 4);
}

#[test]
fn rebase_renames_links_to_itself() {
    let text = "[自己](a.md#y) [別的](b.md) [路徑](./a.md)\n";
    let rewrite = rebase(text, &at("a.md"), &at("z.md"), Some(&root()));
    assert_eq!(rewrite.text, "[自己](z.md#y) [別的](b.md) [路徑](./z.md)\n");
    let rewrite = rebase(text, &at("a.md"), &at("sub/a.md"), Some(&root()));
    assert_eq!(
        rewrite.text,
        "[自己](a.md#y) [別的](../b.md) [路徑](./a.md)\n"
    );
}

#[test]
fn rebase_leaves_links_that_still_resolve_unchanged() {
    let text = "[a](./x/../b.md)\n";
    let rewrite = rebase(text, &at("a.md"), &at("c.md"), Some(&root()));
    assert_eq!(rewrite.text, text);
    assert!(!rewrite.is_changed());
}
