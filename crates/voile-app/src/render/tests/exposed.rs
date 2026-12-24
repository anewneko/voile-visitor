use voile_core::document::{Document, SourceRange};
use voile_core::privacy::{exposed_spans, redact};

use super::leaks::{exposed_words_outside_code, random_document, words};
use super::{page, paragraph_runs};
use crate::render::model::{Node, Privacy, Run};
use crate::render::view::style::Colors;
use crate::theme::tests::assert_contrast;
use crate::theme::{self, DARK, LIGHT};

fn exposed(runs: &[Run]) -> Vec<&str> {
    runs.iter()
        .filter(|run| run.privacy == Privacy::Exposed)
        .map(|run| run.text.as_str())
        .collect()
}

fn in_nodes(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Heading { text, .. } | Node::Paragraph(text) => exposed(text).concat(),
            Node::Quote(body) | Node::Footnote { body, .. } => in_nodes(body),
            Node::List { items, .. } => items.iter().map(|item| in_nodes(&item.body)).collect(),
            Node::Table(table) => table
                .header
                .iter()
                .chain(table.rows.iter().flatten())
                .map(|cell| exposed(cell).concat())
                .collect(),
            _ => String::new(),
        })
        .collect()
}

fn exposed_in(source: &str) -> String {
    let page = page(source);
    (0..page.len())
        .map(|block| in_nodes(page.nodes(block)))
        .collect()
}

#[test]
fn markers_that_do_not_work_get_the_warning_until_fixed() {
    for (broken, shown, fixed) in [
        ("密碼 >!pw 尾\n下一行", ">!pw 尾", "密碼 >!pw!< 尾\n下一行"),
        (">!pw\n", "!pw", ">!pw!<\n"),
        ("- 甲 >!pw\n- 乙", ">!pw", "- 甲 >!pw!<\n- 乙"),
        ("> 甲 >!pw\n> 乙", ">!pw", "> 甲 >!pw!<\n> 乙"),
        (
            "| 甲 |\n|---|\n| >!pw | 尾 |",
            ">!pw",
            "| 甲 |\n|---|\n| >!pw!< | 尾 |",
        ),
        (">!pw!<\n---", ">!pw!<", ">!pw!<\n\n---"),
        ("甲 >!pw!<\n===", ">!pw!<", "甲 >!pw!<\n\n==="),
        ("# 甲 >!pw!< 尾", ">!pw!<", "# 甲 尾\n\n>!pw!<"),
    ] {
        assert_eq!(exposed_in(broken), shown, "{broken:?}");
        assert_eq!(exposed_in(fixed), "", "{fixed:?}");
    }
}

#[test]
fn styled_text_and_code_after_a_missing_close_are_included() {
    let runs = paragraph_runs("甲 >!b **粗** `碼` &amp; 尾\n下一行 >!好!<");
    assert_eq!(exposed(&runs).concat(), ">!b 粗 碼 & 尾");
    let private: String = runs
        .iter()
        .filter(|run| run.privacy == Privacy::Private)
        .map(|run| run.text.as_str())
        .collect();
    assert_eq!(private, "好");
}

#[test]
fn escaped_verbatim_and_plain_quotes_get_no_warning() {
    for source in [
        r"\>!pw",
        "`>!pw`",
        "```\n>!pw\n```",
        "> !pw",
        "空的 >!!<",
        "<p>\n>!pw\n</p>",
    ] {
        assert_eq!(exposed_in(source), "", "{source:?}");
    }
}

#[test]
fn the_warning_background_is_distinct_and_readable() {
    for scheme in [&DARK, &LIGHT] {
        let colors = Colors::from_theme(&theme::theme(scheme.dark));
        assert_eq!(colors.exposed(), scheme.warning);
        assert_contrast(colors.text, colors.exposed(), 4.5, "文字／警告底");
        assert_contrast(colors.link, colors.exposed(), 4.5, "連結／警告底");
        assert_contrast(colors.broken, colors.exposed(), 4.5, "斷鏈／警告底");
        assert_contrast(colors.emphasis, colors.exposed(), 4.5, "強調／警告底");
        assert_contrast(colors.faded, colors.exposed(), 4.5, "標記／警告底");
        for other in [
            colors.private(),
            colors.selection,
            colors.mark,
            colors.mark_current,
            colors.inline_code_background,
        ] {
            assert_ne!(colors.exposed(), other);
        }
    }
}

#[test]
fn everything_warned_about_is_readable_by_ai() {
    let mut seen = 0;
    let mut split_differently = 0;
    for seed in 0..5_000 {
        let text = random_document(seed);
        let page = page(&text);
        let redacted = words(&redact(&text));
        let whole = exposed_spans(&text);
        let document = Document::new(text.as_str());
        for (block, source) in document.blocks().iter().enumerate() {
            let range = source.range();
            let spans = exposed_spans(&text[range.to_range()]);
            let shown = in_nodes(page.nodes(block));
            assert_eq!(
                shown.is_empty(),
                spans.is_empty(),
                "畫面和判斷不同：{text:?}"
            );
            let same = whole
                .iter()
                .filter(|span| range.contains(span.start))
                .map(|span| SourceRange::new(span.start - range.start, span.end - range.start))
                .eq(spans);
            if !same {
                split_differently += 1;
                continue;
            }
            for word in exposed_words_outside_code(page.nodes(block)) {
                seen += 1;
                assert!(redacted.contains(&word), "{word} 其實有遮蔽：{text:?}");
            }
        }
    }
    assert!(seen > 1000, "隨機文件裡沒有生效的標記太少：{seen}");
    assert!(
        split_differently * 100 < seen,
        "逐區塊和整份的判斷差太多：{split_differently}／{seen}"
    );
}
