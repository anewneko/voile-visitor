use super::contents;
use crate::document::Document;
use crate::library::Metadata;
use crate::privacy::{mark_private, redact, redact_plain};

fn hides(text: &str) {
    let redacted = redact(text);
    assert!(!redacted.contains("pw"), "{text:?} 變成 {redacted:?}");
}

#[test]
fn markers_in_code_do_not_steal_the_partner_of_a_real_one() {
    assert_eq!(contents("`>!` 是語法 >!pw!<"), ["pw"]);
    assert_eq!(contents("`>!` 和 `!<` 是語法 >!pw!< 尾"), ["pw"]);
    assert_eq!(contents("``a >! b`` `>!` >!pw!< 和 >!x!<"), ["pw", "x"]);
    assert_eq!(contents(">!甲 `!<` pw!< 尾"), ["甲 `!<` pw"]);
    assert_eq!(contents(">!`>!a!<` pw!<"), ["`>!a!<` pw"]);
    assert_eq!(contents("`>!pw` 外面!<"), Vec::<&str>::new());
    assert_eq!(redact("`>!` 是語法 >!pw!<"), "`>!` 是語法 >!（已遮蔽）!<");
    hides(">!甲 `!<` pw!< 尾");
}

#[test]
fn markers_in_html_and_link_targets_do_not_steal_the_partner_of_a_real_one() {
    assert_eq!(contents("<i title=\">!\">字</i> >!pw!<"), ["pw"]);
    assert_eq!(contents("[a](http://x/>!b) >!pw!<"), ["pw"]);
    assert_eq!(contents("[a](b.md \">! 說明\") >!pw!<"), ["pw"]);
    assert_eq!(contents(">![a](b.md \"!<\") pw!<"), ["[a](b.md \"!<\") pw"]);
    assert_eq!(contents("![圖](a.png \">!\") >!pw!<"), ["pw"]);
}

#[test]
fn image_descriptions_are_shown_as_written_but_redacted() {
    assert_eq!(contents("![>!pw!<](a.png)"), Vec::<&str>::new());
    assert_eq!(
        contents(">!甲 ![乙!<](a.png) pw!<"),
        ["甲 ![乙!<](a.png) pw"]
    );
    assert_eq!(redact("![>!pw!<](a.png)"), "![>!（已遮蔽）!<](a.png)");
}

#[test]
fn pairs_inside_code_are_redacted_line_by_line() {
    assert_eq!(redact("`x >!pw!< y`"), "`x >!（已遮蔽）!< y`");
    assert_eq!(
        redact("```ini\nuser=a\npass=>!pw!< # >!pw2!<\n```\n尾"),
        "```ini\nuser=a\npass=>!（已遮蔽）!< # >!（已遮蔽）!<\n```\n尾"
    );
    assert_eq!(redact("    k: >!pw!<\r\n"), "    k: >!（已遮蔽）!<\r\n");
    assert_eq!(
        redact("- a\n\n  ```\n  >!pw!<\n  ```\n"),
        "- a\n\n  ```\n  >!（已遮蔽）!<\n  ```\n"
    );
    assert_eq!(redact(">!甲 `>!pw!<` 乙!<"), ">!（已遮蔽）!<");
    for unchanged in [
        "```\n>!跨\n行!<\n```",
        "`>!!<`",
        "`>!` 和 `!<`",
        "`>!甲` 乙!<",
    ] {
        assert_eq!(redact(unchanged), unchanged);
    }
}

#[test]
fn a_backslash_before_the_closing_marker_in_code_never_reveals_the_rest() {
    assert_eq!(redact(r"`>!甲\!<pw!<`"), "`>!（已遮蔽）!<`");
    assert_eq!(redact(r"`>!C:\pw\!<`"), "`>!（已遮蔽）!<`");
}

#[test]
fn a_lone_marker_in_another_cell_does_not_steal_the_partner() {
    let table = |row: &str| format!("| a | b | c |\n|---|---|---|\n{row}\n");
    assert_eq!(contents(&table("| >! | x | >!pw!< |")), ["pw"]);
    assert_eq!(contents(&table("| >!x | >!y | >!pw!< |")), ["pw"]);
    assert_eq!(contents(&table("| `>!` | !< | >!pw!< |")), ["pw"]);
}

#[test]
fn escaped_markers_do_not_steal_the_partner() {
    assert_eq!(contents(r"\>! 是語法 >!pw!<"), ["pw"]);
    assert_eq!(contents(r">!甲 \!< pw!<"), [r"甲 \!< pw"]);
}

#[test]
fn text_between_two_rules_is_not_frontmatter() {
    let text = "# 主機\n\n說明\n\n---\n密碼：>!pw!<\n---\n\n+++\n>!pw!<\n+++\n";
    assert_eq!(contents(text), ["pw", "pw"]);
    hides(text);
    let frontmatter = "---\ntitle: >!t!<\n---\n\n---\n密碼：>!pw!<\n---\n";
    assert_eq!(contents(frontmatter), ["pw"]);
    assert!(redact(frontmatter).contains("title: >!t!<"));
}

#[test]
fn whatever_a_single_block_shows_as_private_is_redacted() {
    for text in [
        "段落 [a >!pw][b] 尾!<\n\n[b]: c.md\n",
        "- 項目\n\n  >!pw!<\n\n      >!縮排!<\n",
        "\u{feff}>!pw!<\r\n===\r\n",
    ] {
        let document = Document::new(text);
        let redacted = redact(text);
        for block in document.blocks() {
            for content in contents(&text[block.range().to_range()]) {
                assert!(!redacted.contains(content), "{text:?} 變成 {redacted:?}");
            }
        }
    }
    let footnote = "[^>!a!<] 內文\n\n[^>!a!<]: 註腳\n";
    assert_eq!(
        redact(footnote),
        "[^>!（已遮蔽）!<] 內文\n\n[^>!a!<]: 註腳\n"
    );
}

#[test]
fn control_characters_already_in_the_text_are_not_markers() {
    let text = "前 \u{91}字\u{92} 後";
    let marked = mark_private(text);
    assert_eq!(marked.len(), text.len());
    assert!(!marked.contains(['\u{91}', '\u{92}']));
    assert_eq!(redact(text), text);
}

#[test]
fn flattened_titles_hide_everything_between_the_outer_markers() {
    for heading in [
        r"# 主機 >!甲\!<pw!< 尾",
        "# 主機 >!甲 `!<` pw!< 尾",
        "# 主機 >!甲!< `!<` >!乙 `!<` pw!< 尾",
    ] {
        let title = Metadata::parse(heading).title.unwrap();
        assert_eq!(redact_plain(&title), "主機 >!（已遮蔽）!< 尾", "{heading}");
    }
    assert_eq!(redact_plain("沒有 >! 成對"), "沒有 >! 成對");
    assert_eq!(redact_plain("!< 反過來 >!"), "!< 反過來 >!");
    assert_eq!(redact_plain(">!<"), ">!<");
}

#[test]
fn many_unpaired_markers_stay_fast() {
    let line = "<a href=\">!\"> `>!` | ".repeat(20_000);
    let text = format!("{line}>!pw!<\n");
    let started = std::time::Instant::now();
    hides(&text);
    assert!(started.elapsed().as_secs() < 20);
}
