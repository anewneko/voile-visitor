use crate::amend::{AmendError, replace_text};
use crate::privacy::redact;

fn refused(source: &str, old: &str, new: &str) -> String {
    match replace_text(source, old, new) {
        Err(error) => error.to_string(),
        Ok(changed) => panic!("應該拒絕，卻把 {source:?} 改成 {changed:?}"),
    }
}

#[test]
fn changes_one_place_and_leaves_every_other_byte() {
    let source = "\u{feff}---\r\ntitle: 甲\r\n---\r\n# 標題\r\n\r\n舊的  \r\n混用\n尾巴";
    let changed = replace_text(source, "舊的  \n混用", "新的  \n第二行\n混用").unwrap();
    assert_eq!(
        changed,
        "\u{feff}---\r\ntitle: 甲\r\n---\r\n# 標題\r\n\r\n新的  \r\n第二行\r\n混用\n尾巴"
    );
    assert_eq!(
        replace_text(source, "舊的  \r\n混用", "新的  \r\n混用").unwrap(),
        source.replace("舊的", "新的")
    );
    assert_eq!(
        replace_text(source, "尾巴", "").unwrap(),
        source.strip_suffix("尾巴").unwrap()
    );
    assert_eq!(
        replace_text("\u{feff}甲\n", "\u{feff}甲", "乙").unwrap(),
        "\u{feff}乙\n"
    );
}

#[test]
fn unchanged_line_breaks_inside_the_old_text_keep_their_format() {
    let source = "一\r\n二\r\n三\n四\n五\r\n";
    assert_eq!(
        replace_text(source, "一\n二\n三\n四", "一\n二\n三\n肆").unwrap(),
        "一\r\n二\r\n三\n肆\n五\r\n"
    );
}

#[test]
fn the_old_text_must_appear_exactly_once() {
    let missing = refused("甲乙\n", "丙", "丁");
    assert!(missing.contains("找不到"));
    assert!(refused("甲乙甲\n", "甲", "丁").contains("2 次"));
    assert!(refused("aaa\n", "aa", "b").contains("2 次"));
    assert!(matches!(
        replace_text("甲\n", "", "乙"),
        Err(AmendError::NoOldText)
    ));
    assert!(matches!(
        replace_text("甲\n", "甲", "甲"),
        Err(AmendError::Unchanged)
    ));
}

#[test]
fn a_guess_at_the_private_content_looks_like_text_that_is_not_there() {
    let source = "帳號：admin\n\n密碼：>!hunter2!<\n\n`>!hunter3!<`\n";
    let wrong = refused(source, "letmein", "x");
    for guess in [
        "hunter2",
        "hunter3",
        "hunter",
        "2",
        ">!hunter2!<",
        "密碼：>!hunter2",
    ] {
        assert_eq!(refused(source, guess, "x"), wrong, "{guess}");
    }
    let shown = format!("{source}\n公開的 hunter2\n");
    assert!(
        replace_text(&shown, "hunter2", "x")
            .unwrap()
            .contains(">!hunter2!<")
    );
}

#[test]
fn text_that_reaches_the_private_content_is_refused() {
    let source = "密碼：>!hunter2!<。\n";
    let masked = refused(source, ">!（已遮蔽）!<", "x");
    for old in [
        "（已遮蔽）",
        "密碼：>!（已",
        "蔽）!<。",
        "密碼：>!（已遮蔽）!<。",
    ] {
        assert_eq!(refused(source, old, "x"), masked, "{old}");
    }
    for (old, new) in [(">!", ">!x"), ("!<", "x!<"), ("!<。", "。")] {
        assert!(refused(source, old, new).contains("影響使用者的防窺"));
    }
    assert_eq!(
        replace_text(source, "!<。", "!<，").unwrap(),
        source.replace("。", "，")
    );
}

#[test]
fn edits_next_to_private_content_keep_it() {
    let source = "- 帳號：`admin`\n- 密碼：>!hunter2!<（舊）\n- [官網](a.md)\n";
    assert_eq!(
        replace_text(source, "`admin`", "`root` 或 `me`").unwrap(),
        source.replace("`admin`", "`root` 或 `me`")
    );
    assert_eq!(
        replace_text(source, "（舊）", "（新）").unwrap(),
        source.replace("（舊）", "（新）")
    );
    assert_eq!(
        replace_text(source, "[官網](a.md)", "[官方網站](b.md)").unwrap(),
        source.replace("[官網](a.md)", "[官方網站](b.md)")
    );
    let paragraph = "帳號：admin\n密碼：>!hunter2!<\n備註\n";
    assert_eq!(
        replace_text(paragraph, "admin\n", "root\n\n").unwrap(),
        paragraph.replace("admin\n", "root\n\n")
    );
}

#[test]
fn edits_that_would_reveal_or_move_private_content_are_refused() {
    let source =
        "密碼：>!hunter2!<\n下一行\n\n```\nk=>!pw!<\n```\n\n| a | b |\n|---|---|\n| c | >!t!< |\n";
    let refusal = refused(source, "!<\n下一行", "\n下一行");
    assert!(refusal.contains("影響使用者的防窺"), "{refusal}");
    for (old, new) in [
        ("密碼：>!", "密碼："),
        ("\n下一行", "\n---\n下一行"),
        ("\n下一行", "\n===\n下一行"),
        ("密碼：", "# 密碼："),
        ("密碼：", "<!--\n"),
        ("密碼：", "`密碼："),
        ("密碼：", "<b title=\""),
        ("密碼：", "[x]("),
        ("密碼：", "    密碼："),
        ("密碼：", "```\n密碼："),
        ("密碼：", "密碼 >!a!< "),
        ("密碼：", "密碼 >! "),
        ("密碼：", "密碼：\\"),
        ("下一行", "下一行 >!新!<"),
        ("```\nk=", "k="),
        ("k=", "k=>!"),
        ("|---|---|\n", ""),
        ("| c | ", "| c | d | "),
    ] {
        assert_eq!(refused(source, old, new), refusal, "{old:?} → {new:?}");
    }
}

#[test]
fn a_whole_document_can_not_slip_into_frontmatter_or_html() {
    let source = "說明\n\n密碼：>!hunter2!<\n\n---\n";
    assert!(refused(source, "說明\n\n", "---\n").contains("防窺"));
    assert!(refused(source, "說明\n\n", "<div>\n").contains("防窺"));
    assert!(refused(source, "說明\n\n", "~~~\n").contains("防窺"));
    let frontmatter = "---\ntitle: >!t!<\n---\n內文\n";
    assert_eq!(redact(frontmatter), frontmatter);
    assert!(refused(frontmatter, "\n---\n內文", "\n\n內文").contains("防窺"));
}

#[test]
fn a_guess_written_as_a_link_definition_does_not_answer() {
    let linked = "[帳密][>!hunter2!<]\n\n尾\n";
    let outcomes =
        ["hunter2", "letmein"].map(|guess| refused(linked, "尾", &format!("[>!{guess}!<]: a.md")));
    assert_eq!(outcomes[0], outcomes[1]);
    let plain = "密碼：>!hunter2!<。\n\n尾\n";
    assert!(refused(plain, "。", "]").contains("防窺"));
    assert!(refused(plain, "密碼：", "[帳密][").contains("防窺"));
}

#[test]
fn a_markup_character_does_not_reveal_what_the_private_content_holds() {
    for content in ["hunter2", "hun`ter", "hun>ter", "a](b", "a|b", "[a]"] {
        let source = format!("密碼：>!{content}!< 尾\n\n別段\n");
        assert_eq!(redact(&source), "密碼：>!（已遮蔽）!< 尾\n\n別段\n");
        for new in ["`", "<x a=", ")", "]", "|\n---|---", "[a]: b"] {
            assert!(refused(&source, " 尾", new).contains("防窺"), "{content}");
        }
        assert!(replace_text(&source, " 尾", " 尾巴").is_ok(), "{content}");
        assert!(replace_text(&source, "別段", "`別段` <b> [a](b)").is_ok());
    }
}
