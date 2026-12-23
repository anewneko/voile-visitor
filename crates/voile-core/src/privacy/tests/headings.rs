use super::{contents, toggled};
use crate::document::{BlockKind, Document, SourceRange};
use crate::link::slug;
use crate::privacy::{in_headings, is_private, redact, toggle_private};

const HEADINGS: [&str; 12] = [
    "# 主機 >!pw!< 尾",
    "###### >!pw!< 和 >!pw2!< ######",
    ">!pw!<\n===\n",
    ">!pw!<\r\n---\r\n",
    "帳號\n>!pw!<\n---",
    "- # >!pw!<\n- 甲\n  >!pw!<\n  ---\n",
    "> ## >!pw!<\n",
    "1. > # **>!pw!<**\n",
    "# `>!pw!<` 與 ![>!pw!<](a.png)",
    "# [>!pw!<](a.md)",
    "\u{feff}>!pw!<\n===\n",
    "# >!甲\\!<pw!<b>乙",
];

fn all(text: &str) -> [SourceRange; 1] {
    [SourceRange::new(0, text.len())]
}

#[test]
fn headings_are_never_private_and_read_as_written() {
    for text in HEADINGS {
        assert_eq!(contents(text), Vec::<&str>::new(), "{text:?}");
        assert_eq!(redact(text), text);
        assert!(!is_private(text, &all(text)), "{text:?}");
    }
}

#[test]
fn a_leading_marker_above_an_underline_stays_a_heading() {
    for (text, level) in [(">!pw!<\n===\n", 1), (">!pw!<\n---\n", 2)] {
        let document = Document::new(text);
        assert_eq!(document.blocks().len(), 1, "{text:?}");
        assert_eq!(document.blocks()[0].kind(), BlockKind::Heading { level });
        assert_eq!(document.blocks()[0].heading_text(), Some(">!pw!<"));
    }
}

#[test]
fn headings_with_markers_keep_their_text_and_anchor() {
    for (text, heading, anchor) in [
        (
            "# 主機 >!內網 A!< 尾",
            "主機 >!內網 A!< 尾",
            "主機-內網-a-尾",
        ),
        (">!pw!<\n===", ">!pw!<", "pw"),
        ("帳號\n>!pw!<\n---", "帳號 >!pw!<", "帳號-pw"),
        ("# 帳密>!pw!<b>x", "帳密>!pw!<b>x", "帳密pwbx"),
        ("# >!甲\\!<pw!<乙", ">!甲!<pw!<乙", "甲pw乙"),
        ("# `>!a!<` >!**b**!<", ">!a!< >!b!<", "a-b"),
    ] {
        let document = Document::new(text);
        let found = document.blocks()[0].heading_text().unwrap();
        assert_eq!(found, heading, "{text:?}");
        assert_eq!(slug(found), anchor, "{text:?}");
    }
}

#[test]
fn everything_around_a_heading_stays_private() {
    let text = "# >!標題!<\n>!pw!<\n\n- ## >!小節!<\n\n  >!pw!< `>!pw!<`\n\n\
                > >!pw!<\n\n| >!pw!< |\n|---|\n| >!pw!< |\n\n>!底線!<\n---\n>!pw!<\n";
    assert_eq!(contents(text), ["pw"; 6]);
    let redacted = redact(text);
    assert!(!redacted.contains("pw"), "{redacted}");
    for heading in ["# >!標題!<", "## >!小節!<", ">!底線!<\n---"] {
        assert!(redacted.contains(heading), "{redacted}");
    }
}

#[test]
fn control_characters_in_a_heading_are_not_markers() {
    let text = "# 前 \u{81}字\u{8d} >!甲!<";
    let document = Document::new(text);
    assert_eq!(
        document.blocks()[0].heading_text(),
        Some("前 \u{81}字\u{8d} >!甲!<")
    );
    assert_eq!(redact(text), text);
}

#[test]
fn toggling_does_nothing_inside_a_heading() {
    for text in ["# 主機 pw", "主機 pw\n===", "- # pw", "# >!pw!<"] {
        assert!(toggle_private(text, &all(text)).is_none(), "{text:?}");
        assert!(in_headings(text, &all(text)), "{text:?}");
    }
    let caret = |at: usize| [SourceRange::new(at, at)];
    assert!(in_headings("# 甲\n\n乙", &caret(3)));
    assert!(!in_headings("- # 甲\n- 乙", &caret("- # 甲\n".len())));
    assert!(!in_headings("甲", &all("甲")));
    assert!(!in_headings("", &[]));
}

#[test]
fn toggling_a_mixed_selection_skips_the_headings() {
    let text = "# 主機\n\n密碼 pw\n\n小節\n---\n\n- # 項目\n- pw2\n";
    let wrapped = "# 主機\n\n>!密碼 pw!<\n\n小節\n---\n\n- # 項目\n- >!pw2!<\n";
    assert!(!in_headings(text, &all(text)));
    assert_eq!(toggled(text, 0..text.len()).unwrap(), wrapped);
    assert!(is_private(wrapped, &all(wrapped)));
    assert_eq!(toggled(wrapped, 0..wrapped.len()).unwrap(), text);
}
