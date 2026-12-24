use crate::amend::{AmendError, append_to_section};

fn refused(source: &str, section: &str, text: &str) -> String {
    append_to_section(source, section, text)
        .unwrap_err()
        .to_string()
}

#[test]
fn adds_after_the_last_block_of_the_section_and_its_children() {
    let source = "# 書\n\n前言\n\n## 甲\n\n內容\n\n### 子\n\n子內容\n\n## 乙\n\n尾\n";
    assert_eq!(
        append_to_section(source, "甲", "新的一段\n").unwrap(),
        "# 書\n\n前言\n\n## 甲\n\n內容\n\n### 子\n\n子內容\n\n新的一段\n\n## 乙\n\n尾\n"
    );
    assert_eq!(
        append_to_section(source, "### 子", "新").unwrap(),
        source.replace("子內容\n", "子內容\n\n新\n")
    );
    assert_eq!(
        append_to_section(source, "#乙", "\n\n新\n\n").unwrap(),
        "# 書\n\n前言\n\n## 甲\n\n內容\n\n### 子\n\n子內容\n\n## 乙\n\n尾\n\n新\n"
    );
}

#[test]
fn keeps_the_byte_order_mark_line_endings_and_missing_final_newline() {
    assert_eq!(
        append_to_section("\u{feff}# 甲\r\n內容\r\n# 乙\r\n尾", "甲", "一\n二").unwrap(),
        "\u{feff}# 甲\r\n內容\r\n\r\n一\r\n二\r\n\r\n# 乙\r\n尾"
    );
    assert_eq!(
        append_to_section("\u{feff}# 甲\r\n\r\n尾", "甲", "新").unwrap(),
        "\u{feff}# 甲\r\n\r\n尾\r\n\r\n新"
    );
    assert_eq!(append_to_section("# 甲", "甲", "新").unwrap(), "# 甲\n\n新");
}

#[test]
fn a_list_can_be_continued() {
    assert_eq!(
        append_to_section("# 甲\n\n- 一\n", "甲", "- 二").unwrap(),
        "# 甲\n\n- 一\n\n- 二\n"
    );
}

#[test]
fn an_unknown_or_ambiguous_section_is_explained_with_anchors() {
    let source = "# 書\n\n## 例\n\n一\n\n## 例\n\n二\n";
    let missing = refused(source, "沒有", "新");
    assert!(missing.contains("例（#例-1）"), "{missing}");
    let ambiguous = refused(source, "例", "新");
    assert!(ambiguous.contains("#例、#例-1"), "{ambiguous}");
    assert_eq!(
        append_to_section(source, "#例-1", "新").unwrap(),
        "# 書\n\n## 例\n\n一\n\n## 例\n\n二\n\n新\n"
    );
    assert!(refused(source, "# 例", "新").contains("找不到章節"));
    assert!(refused("內文\n", "例", "新").contains("沒有標題"));
    assert!(matches!(
        append_to_section(source, "書", " \n"),
        Err(AmendError::NoText)
    ));
}

#[test]
fn text_that_would_run_into_its_neighbours_is_refused() {
    let source = "# 甲\n\n- 一\n\n# 乙\n\n尾\n";
    assert!(refused(source, "甲", "```\n沒有結尾").contains("混在一起"));
    assert!(refused("# 甲\n\n```\n沒有結尾\n", "甲", "新").contains("混在一起"));
    assert!(refused("# 甲\n\n<!-- 沒有結尾\n", "甲", "新").contains("混在一起"));
}

#[test]
fn sections_with_private_content_can_grow_without_changing_it() {
    let source = "# 甲\n\n密碼：>!a`b!<\n\n# 乙\n\n>!c!<\n";
    assert_eq!(
        append_to_section(source, "甲", "`新` 的 [一段](b.md)").unwrap(),
        "# 甲\n\n密碼：>!a`b!<\n\n`新` 的 [一段](b.md)\n\n# 乙\n\n>!c!<\n"
    );
    for text in ["新 >!d!<", "```\n沒有結尾", "[甲]: >!d!<\n\n>!e!<"] {
        assert!(
            refused(source, "甲", text).contains("影響使用者的防窺"),
            "{text}"
        );
    }
}
