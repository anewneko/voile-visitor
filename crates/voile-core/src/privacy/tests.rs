mod blind;
mod exposed;
mod headings;
mod leaks;

use super::{
    CLOSE_SENTINEL, OPEN_SENTINEL, is_private, mark_private, private_spans, redact,
    restore_markers, toggle_private,
};
use crate::document::{BlockKind, Document, SourceRange};
use crate::markup::apply_edits;

fn contents(text: &str) -> Vec<&str> {
    private_spans(text)
        .into_iter()
        .map(|span| &text[span.content().to_range()])
        .collect()
}

#[test]
fn finds_spans_in_paragraphs_lists_quotes_and_tables_but_not_headings() {
    assert_eq!(contents("密碼：>!hunter2!< 結束"), ["hunter2"]);
    assert_eq!(contents("# 標題 >!秘密!<"), Vec::<&str>::new());
    assert_eq!(contents("- 帳號 >!a!<\n- >!b!<"), ["a", "b"]);
    assert_eq!(contents("> 引言 >!c!<"), ["c"]);
    assert_eq!(
        contents("| 帳號 | 密碼 |\n|---|---|\n| me | >!pw!< |"),
        ["pw"]
    );
    assert_eq!(contents(">!x!< 和 >!y!<"), ["x", "y"]);
}

#[test]
fn a_line_starting_with_the_marker_is_private_not_a_quote() {
    let text = "帳號：admin\n>!hunter2!<\n";
    assert_eq!(contents(text), ["hunter2"]);
    let document = Document::new(text);
    assert_eq!(document.blocks().len(), 1);
    assert_eq!(document.blocks()[0].kind(), BlockKind::Paragraph);
    let quote = Document::new(">! 注意\n");
    assert_eq!(quote.blocks()[0].kind(), BlockKind::BlockQuote);
    assert_eq!(contents(">! 注意\n"), Vec::<&str>::new());
    assert_eq!(contents(">! 有空白 !<"), [" 有空白 "]);
}

#[test]
fn spans_stay_on_one_line_and_need_content() {
    assert_eq!(contents(">!跨\n行!<"), Vec::<&str>::new());
    assert_eq!(contents("空的 >!!< 和 >!  !<"), Vec::<&str>::new());
    assert_eq!(contents("只有開頭 >!"), Vec::<&str>::new());
}

#[test]
fn escaped_markers_do_not_count() {
    assert_eq!(contents(r"\>!不是!<"), Vec::<&str>::new());
    assert_eq!(contents(r">!含有 \!< 的內容!<"), [r"含有 \!< 的內容"]);
    assert_eq!(contents(r"\\>!是!<"), ["是"]);
}

#[test]
fn code_html_links_and_frontmatter_are_left_alone() {
    assert_eq!(contents("`>!程式碼!<`"), Vec::<&str>::new());
    assert_eq!(contents("```\n>!區塊!<\n```"), Vec::<&str>::new());
    assert_eq!(contents("    >!縮排程式碼!<"), Vec::<&str>::new());
    assert_eq!(contents("<div>\n>!html!<\n</div>"), Vec::<&str>::new());
    assert_eq!(contents("[連結](http://x/>!a!<)"), Vec::<&str>::new());
    assert_eq!(contents("---\ntitle: >!t!<\n---\n本文"), Vec::<&str>::new());
    assert_eq!(contents("`a` >!b!< `c`"), ["b"]);
    assert_eq!(contents(">!含 `code` 也可以!<"), ["含 `code` 也可以"]);
    assert_eq!(contents("\u{feff}---\nx: 1\n---\n>!a!<"), ["a"]);
}

#[test]
fn spans_must_open_and_close_in_the_same_cell() {
    assert_eq!(
        contents("| >!a | b!< |\n|---|---|\n| c | d |"),
        Vec::<&str>::new()
    );
}

#[test]
fn nests_freely_with_other_inline_styles() {
    assert_eq!(contents("**粗 >!pw!<**"), ["pw"]);
    assert_eq!(contents(">!**粗**!<"), ["**粗**"]);
    assert_eq!(contents("[>!連結文字!<](a.md)"), ["連結文字"]);
}

#[test]
fn marking_keeps_byte_offsets_and_restores() {
    let text = "前 >!秘密!< 後";
    let marked = mark_private(text);
    assert_eq!(marked.len(), text.len());
    assert_eq!(marked, format!("前 {OPEN_SENTINEL}秘密{CLOSE_SENTINEL} 後"));
    assert_eq!(restore_markers(&marked), text);
    assert!(matches!(
        mark_private("沒有防窺"),
        std::borrow::Cow::Borrowed(_)
    ));
}

#[test]
fn redaction_replaces_only_the_content() {
    let text = "---\r\ntitle: t\r\n---\r\n帳號：a\r\n密碼：>!hunter2!<\r\n`>!code!<`\r\n";
    assert_eq!(
        redact(text),
        "---\r\ntitle: t\r\n---\r\n帳號：a\r\n密碼：>!（已遮蔽）!<\r\n`>!（已遮蔽）!<`\r\n"
    );
    assert_eq!(redact(">!a!<>!bb!<"), ">!（已遮蔽）!<>!（已遮蔽）!<");
}

fn toggled(text: &str, range: std::ops::Range<usize>) -> Option<String> {
    toggle_private(text, &[SourceRange::from(range)]).map(|edits| apply_edits(text, &edits))
}

#[test]
fn toggling_wraps_and_unwraps_a_selection() {
    let text = "密碼：hunter2 結束";
    let start = text.find("hunter2").unwrap();
    let range = start..start + 7;
    assert!(!is_private(text, &[range.clone().into()]));
    let wrapped = toggled(text, range).unwrap();
    assert_eq!(wrapped, "密碼：>!hunter2!< 結束");
    let inner = wrapped.find("hunter2").unwrap();
    assert!(is_private(&wrapped, &[(inner + 1..inner + 3).into()]));
    assert_eq!(toggled(&wrapped, inner + 1..inner + 3).unwrap(), text);
}

#[test]
fn toggling_across_lines_wraps_each_line_without_prefixes() {
    let text = "> 第一行\n> 第二行\n";
    let start = text.find('第').unwrap();
    let end = text.rfind('行').unwrap() + '行'.len_utf8();
    assert_eq!(
        toggled(text, start..end).unwrap(),
        "> >!第一行!<\n> >!第二行!<\n"
    );
}

#[test]
fn toggling_a_partly_private_selection_merges_the_spans() {
    let text = "甲 >!乙!< 丙";
    assert_eq!(toggled(text, 0..text.len()).unwrap(), ">!甲 乙 丙!<");
}

#[test]
fn toggling_extends_out_of_inline_code_and_trims_spaces() {
    let text = "值 `abc` 尾";
    let inside_code = text.find('b').unwrap();
    assert_eq!(
        toggled(text, inside_code..text.len()).unwrap(),
        "值 >!`abc` 尾!<"
    );
    let whole_code = text.find("abc").unwrap();
    assert_eq!(
        toggled(text, whole_code..whole_code + 3).unwrap(),
        "值 >!`abc`!< 尾"
    );
    assert_eq!(toggled("  前後空白  ", 0..14).unwrap(), "  >!前後空白!<  ");
    assert!(toggled("```\ncode\n```", 4..8).is_none());
}
