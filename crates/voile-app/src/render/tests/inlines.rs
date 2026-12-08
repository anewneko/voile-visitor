use super::{page, paragraph_runs, text_of};
use crate::render::font::Face;
use crate::render::model::{Mark, Run};

fn find<'a>(runs: &'a [Run], text: &str) -> &'a Run {
    runs.iter()
        .find(|run| run.text == text)
        .unwrap_or_else(|| panic!("找不到 {text:?}：{runs:?}"))
}

#[test]
fn strong_emphasis_and_strikethrough_choose_faces() {
    let runs = paragraph_runs("**粗體** *斜體* *italic* ***粗斜 bold*** ~~刪除~~");
    let style = |text: &str| {
        let run = find(&runs, text);
        (run.face, run.accent)
    };
    assert_eq!(style("粗體"), (Face::Bold, false));
    assert_eq!(style("斜體"), (Face::Body, true));
    assert_eq!(style("italic"), (Face::LatinItalic, false));
    assert_eq!(style("粗斜 "), (Face::Bold, true));
    assert_eq!(style("bold"), (Face::LatinBoldItalic, false));
    let struck = find(&runs, "刪除");
    assert!(struck.strikethrough);
    assert_eq!((struck.face, struck.accent), (Face::Body, false));
}

#[test]
fn only_wide_text_inside_emphasis_is_accented() {
    let runs = paragraph_runs("前*中文 English 「引號」字*後 `*碼*` *`強調中的碼`*");
    assert!(!find(&runs, "前").accent);
    assert!(find(&runs, "中文 ").accent);
    assert!(!find(&runs, "English ").accent);
    assert!(find(&runs, "「引號」字").accent);
    assert!(!find(&runs, "後 ").accent);
    assert!(
        runs.iter()
            .filter(|run| matches!(run.mark, Mark::Code { .. }))
            .all(
                |run| !run.accent && matches!(run.face, Face::Body | Face::Mono | Face::MonoItalic)
            )
    );
}

#[test]
fn inline_code_marks_first_and_last_segment() {
    let runs = paragraph_runs("看 `let 書 = 1` 這裡");
    let code: Vec<&Run> = runs
        .iter()
        .filter(|run| matches!(run.mark, Mark::Code { .. }))
        .collect();
    let pieces: Vec<&str> = code.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(pieces, ["let ", "書", " = 1"]);
    assert_eq!(
        code[0].mark,
        Mark::Code {
            first: true,
            last: false
        }
    );
    assert_eq!(
        code[1].mark,
        Mark::Code {
            first: false,
            last: false
        }
    );
    assert_eq!(
        code[2].mark,
        Mark::Code {
            first: false,
            last: true
        }
    );
    assert_eq!(code[0].face, Face::Mono);
    assert_eq!(code[1].face, Face::Body);
}

#[test]
fn soft_break_between_wide_characters_adds_no_space() {
    let runs = paragraph_runs("中文段落\n接續的行\nand English\nwords");
    assert_eq!(text_of(&runs), "中文段落接續的行 and English words");
}

#[test]
fn hard_breaks_become_newlines() {
    let runs = paragraph_runs("第一行  \n第二行<br>第三行<span>保留</span>");
    assert_eq!(text_of(&runs), "第一行\n第二行\n第三行<span>保留</span>");
    assert_eq!(find(&runs, "<span>").mark, Mark::Faded);
}

#[test]
fn links_record_targets_in_order() {
    let page = page("[甲](./a.md) 與 [乙 **粗**](../b.md#錨點) 和 <https://example.com>");
    assert_eq!(
        page.links(0),
        ["./a.md", "../b.md#錨點", "https://example.com"]
    );
    let crate::render::model::Node::Paragraph(runs) = &page.nodes(0)[0] else {
        panic!("應為段落");
    };
    assert_eq!(find(runs, "甲").link, Some(0));
    assert_eq!(find(runs, "粗").link, Some(1));
    assert_eq!(find(runs, "粗").face, Face::Bold);
    assert_eq!(find(runs, " 與 ").link, None);
}

#[test]
fn reference_links_resolve_definitions_from_other_blocks() {
    let page = page(
        "見 [維基][Wiki] 與 [縮寫] 與 [未定義][nope]。\n\n[wiki]: https://zh.wikipedia.org\n[縮寫]: ./abbr.md\n",
    );
    assert_eq!(page.links(0), ["https://zh.wikipedia.org", "./abbr.md"]);
    let crate::render::model::Node::Paragraph(runs) = &page.nodes(0)[0] else {
        panic!("應為段落");
    };
    assert!(text_of(runs).contains("[未定義][nope]"));
}

#[test]
fn footnote_references_show_numbers_or_literal_text() {
    let page = page("甲[^x]乙[^missing]。\n\n[^x]: 註\n");
    let crate::render::model::Node::Paragraph(runs) = &page.nodes(0)[0] else {
        panic!("應為段落");
    };
    assert_eq!(find(runs, "[1]").mark, Mark::FootnoteReference);
    assert!(text_of(runs).contains("[^missing]"));
}

#[test]
fn images_render_as_faded_placeholder() {
    let runs = paragraph_runs("![插圖說明](./a.png)");
    assert_eq!(text_of(&runs), "[圖片：插圖說明]");
    assert!(runs.iter().all(|run| run.mark == Mark::Faded));
}
