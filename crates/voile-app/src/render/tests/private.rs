use super::{only_node, page, paragraph_runs, text_of};
use crate::render::model::{Node, Privacy};
use crate::render::select::{PieceKey, Selection, Spot};
use crate::render::view::style::Colors;
use crate::theme::tests::assert_contrast;
use crate::theme::{self, DARK, LIGHT};

fn private_texts(source: &str) -> Vec<String> {
    paragraph_runs(source)
        .into_iter()
        .filter(|run| run.privacy == Privacy::Private)
        .map(|run| run.text)
        .collect()
}

#[test]
fn private_text_is_shown_without_markers() {
    let runs = paragraph_runs("密碼：>!hunter2!< 結束");
    assert_eq!(text_of(&runs), "密碼：hunter2 結束");
    assert_eq!(private_texts("密碼：>!hunter2!< 結束"), ["hunter2"]);
    assert_eq!(
        private_texts(">!**粗** 和 `碼`!< 外面"),
        ["粗", " 和 ", "碼"]
    );
    assert_eq!(private_texts("`>!程式碼!<`"), Vec::<String>::new());
    assert_eq!(text_of(&paragraph_runs("`>!程式碼!<`")), ">!程式碼!<");
}

#[test]
fn a_line_starting_with_the_marker_renders_as_a_paragraph() {
    assert_eq!(private_texts(">!pw!<"), ["pw"]);
    assert!(matches!(only_node(">! 引言\n"), Node::Quote(_)));
    let page = page("| 帳號 | 密碼 |\n|---|---|\n| me | >!pw!< |\n");
    let Node::Table(table) = &page.nodes(0)[0] else {
        panic!("應為表格");
    };
    assert!(
        table.rows[0][1]
            .iter()
            .any(|run| run.privacy == Privacy::Private && run.text == "pw")
    );
}

#[test]
fn headings_show_the_markers_without_a_private_background() {
    for source in ["# 主機 >!pw!<", "主機 >!pw!<\n===", "主機 >!pw!<\n---"] {
        let Node::Heading { text, .. } = only_node(source) else {
            panic!("應為標題：{source:?}");
        };
        assert_eq!(text_of(&text), "主機 >!pw!<");
        assert!(
            text.iter().all(|run| run.privacy != Privacy::Private),
            "{source:?}"
        );
    }
    let Node::Heading { text, .. } = only_node(">!pw!<\n---") else {
        panic!("應為標題");
    };
    assert_eq!(text_of(&text), ">!pw!<");
    let Node::List { items, .. } = only_node("- # >!a!<\n- >!b!<") else {
        panic!("應為清單");
    };
    let shown: Vec<(String, bool)> = items
        .iter()
        .map(|item| match &item.body[0] {
            Node::Heading { text, .. } | Node::Paragraph(text) => (
                text_of(text),
                text.iter().any(|run| run.privacy == Privacy::Private),
            ),
            other => panic!("應為標題或段落：{other:?}"),
        })
        .collect();
    assert_eq!(shown, [(">!a!<".to_owned(), false), ("b".to_owned(), true)]);
}

fn select(block: usize, piece: usize, from: usize, to: usize) -> Selection {
    let spot = |offset| Spot {
        key: PieceKey { block, piece },
        offset,
    };
    Selection {
        anchor: spot(from),
        focus: spot(to),
    }
}

fn sources(source: &str, selection: Selection) -> Vec<String> {
    let mut page = page(source);
    page.set_selection(Some(selection));
    page.selection_sources()
        .into_iter()
        .map(|(_, range)| source[range].to_owned())
        .collect()
}

#[test]
fn copying_gives_the_real_content() {
    let mut page = page("密碼：>!hunter2!<");
    let start = "密碼：".len();
    page.set_selection(Some(select(0, 0, start, start + 7)));
    assert_eq!(page.selected_text().as_deref(), Some("hunter2"));
}

#[test]
fn selections_map_back_to_the_source() {
    let text = "密碼：hunter2 結束";
    let start = "密碼：".len();
    assert_eq!(sources(text, select(0, 0, start, start + 7)), ["hunter2"]);
    let bold = "前 **粗體** 後";
    assert_eq!(sources(bold, select(0, 0, 0, "前 粗".len())), ["前 **粗"]);
    let wrapped = "第一行\n第二行";
    assert_eq!(
        sources(wrapped, select(0, 0, "第一".len(), "第一行第二".len())),
        ["行\n第二"]
    );
    let escaped = r"a\*b &amp; c";
    assert_eq!(
        sources(escaped, select(0, 0, 0, "a*b &".len())),
        [r"a\*b &"]
    );
    let private = "甲 >!乙丙!< 丁";
    assert_eq!(
        sources(private, select(0, 0, "甲 乙".len(), "甲 乙丙".len())),
        ["丙"]
    );
    let heading = "# 甲 >!乙丙!< 丁";
    assert_eq!(
        sources(heading, select(0, 0, "甲 ".len(), "甲 >!乙丙!<".len())),
        [">!乙丙!<"]
    );
    let table = "| a | b |\n|---|---|\n| 值 | 帳號 |\n";
    assert_eq!(sources(table, select(0, 3, 0, "帳號".len())), ["帳號"]);
}

#[test]
fn the_private_background_is_distinct_and_readable() {
    for scheme in [&DARK, &LIGHT] {
        let colors = Colors::from_theme(&theme::theme(scheme.dark));
        assert_contrast(colors.text, colors.private(), 4.5, "文字／防窺底");
        assert_contrast(colors.link, colors.private(), 4.5, "連結／防窺底");
        assert_contrast(colors.emphasis, colors.private(), 4.5, "強調／防窺底");
        assert_ne!(colors.private(), colors.selection);
        assert_ne!(colors.private(), colors.mark);
        assert_ne!(colors.private(), colors.inline_code_background);
    }
}
