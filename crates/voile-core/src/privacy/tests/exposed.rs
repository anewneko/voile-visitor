use crate::document::Document;
use crate::privacy::{count_exposed, exposed_spans, redact};

fn exposed(text: &str) -> Vec<&str> {
    exposed_spans(text)
        .into_iter()
        .map(|range| &text[range.to_range()])
        .collect()
}

const NONE: Vec<&str> = Vec::new();

#[test]
fn a_missing_close_is_exposed_to_the_end_of_the_line() {
    assert_eq!(exposed("密碼：>!hunter2 結束"), [">!hunter2 結束"]);
    assert_eq!(exposed("甲 >!a  \r\n乙 >!b\r\n"), [">!a", ">!b"]);
    assert_eq!(exposed(">!a!< 和 >!b"), [">!b"]);
    assert_eq!(exposed(">!甲 >!乙"), [">!甲 >!乙"]);
    assert_eq!(exposed(r">!甲 \!<"), [r">!甲 \!<"]);
    assert_eq!(exposed(">!甲 `乙!<` 丙"), [">!甲 `乙!<` 丙"]);
    assert_eq!(exposed("**粗 >!pw** 後"), [">!pw** 後"]);
    assert_eq!(exposed("[>!pw](a.md)"), [">!pw](a.md)"]);
    assert_eq!(exposed(">!跨\n行!<"), [">!跨"]);
    assert_eq!(exposed("甲 >![乙"), [">![乙"]);
}

#[test]
fn a_leading_marker_without_a_close_is_exposed_but_a_plain_quote_is_not() {
    assert_eq!(exposed(">!密碼"), [">!密碼"]);
    assert_eq!(exposed("帳號 admin\n>!密碼\n尾"), [">!密碼"]);
    assert_eq!(exposed("- 甲\n  >!密碼\n"), [">!密碼"]);
    assert_eq!(exposed(">>!密碼"), [">!密碼"]);
    assert_eq!(exposed("> !密碼"), NONE);
    assert_eq!(exposed("> 引言\n> ! 驚嘆"), NONE);
    assert_eq!(exposed(">![圖](a.png)"), NONE);
}

#[test]
fn a_missing_close_is_found_in_lists_quotes_and_table_cells() {
    assert_eq!(
        exposed("- 甲 >!a\n- >!b\n1. [ ] >!c"),
        [">!a", ">!b", ">!c"]
    );
    assert_eq!(exposed("> 引言 >!a\n> >!b"), [">!a", ">!b"]);
    let table = "| 帳號 >!h | 密碼 |\n|---|---|\n| >!a | >!b!< |\n| c | >!`d` e |\n";
    assert_eq!(exposed(table), [">!h", ">!a", ">!`d` e"]);
    assert_eq!(exposed("| >!a | b!< |\n|---|---|\n| c | d |"), [">!a"]);
    assert_eq!(exposed("> a | b\n> ---|---\n>!c | d"), [">!c"]);
}

#[test]
fn markers_in_headings_are_exposed() {
    for text in [
        "# 主機 >!pw!< 尾",
        "主機 >!pw!<\n===",
        ">!pw!<\n---\n",
        ">!pw!<\r\n===\r\n",
        "帳號\n>!pw!<\n---",
        "- # >!pw!<\n",
        "- 甲\n  >!pw!<\n  ---\n",
        "> ## >!pw!<\n",
        "文\n\n---\n密碼：>!pw!<\n---\n",
        "\u{feff}>!pw!<\n---\n",
    ] {
        assert_eq!(exposed(text), [">!pw!<"], "{text:?}");
    }
    assert_eq!(exposed("# >!a!< 和 >!b!<"), [">!a!<", ">!b!<"]);
    assert_eq!(exposed("# 主機 >!pw"), [">!pw"]);
}

#[test]
fn working_escaped_empty_and_verbatim_markers_are_not_exposed() {
    for text in [
        "密碼：>!pw!<",
        ">!pw!<\n\n---",
        "- >!a!<\n\n> >!b!<\n\n| >!c!< |\n|---|\n| >!d!< |",
        r"\>!pw",
        r"# \>!pw!<",
        "空的 >!!< 和 >!  !<",
        "# >!!<",
        "只有開頭 >!",
        "| >! | 乙 |\n|---|---|",
        "| >!| 乙 |\n|---|---|",
        "只有結尾 !<",
        "`>!pw` 和 ``>!pw``",
        "# `>!pw!<`",
        "```\n>!pw\n```",
        "    >!pw",
        "<div>!\n>!pw\n</div>",
        "甲<b>!乙</b>",
        "<https://a.b>!乙",
        "[甲](a.md \">!乙\")",
        "![>!甲](a.png)",
        "---\ntitle: >!t\n---\n本文",
        "[a]: b.md \">!t\"",
    ] {
        assert_eq!(exposed(text), NONE, "{text:?}");
    }
}

#[test]
fn closing_or_separating_makes_the_warning_go_away() {
    assert_eq!(exposed("- 密碼 >!pw"), [">!pw"]);
    assert_eq!(exposed("- 密碼 >!pw!<"), NONE);
    assert_eq!(exposed(">!pw!<\n---"), [">!pw!<"]);
    assert_eq!(exposed(">!pw!<\n\n---"), NONE);
}

#[test]
fn exposed_content_is_what_the_redacted_text_still_shows() {
    let text = "# 標題 >!a1!<\n\n甲 >!a2!< 乙 >!a3\n\n>!a4\n\n>!a5!<\n---\n";
    assert_eq!(exposed(text), [">!a1!<", ">!a3", ">!a4", ">!a5!<"]);
    assert_eq!(redact(text), text.replace("a2", "（已遮蔽）"));
    assert_eq!(count_exposed(&Document::new(text)), 4);
}

#[test]
fn counting_ignores_what_a_block_hides_on_its_own() {
    let text = "| a | b |\n|---|---|\n>!|甲!<>!乙\n";
    assert_eq!(redact(text), text.replace("|甲", "（已遮蔽）"));
    assert_eq!(count_exposed(&Document::new(text)), 1);
    assert_eq!(count_exposed(&Document::new("---\nt: >!a\n---\n文")), 0);
}
