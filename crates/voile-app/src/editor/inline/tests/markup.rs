use crate::editor::inline::display::Display;
use crate::editor::inline::markup::{Kind, Markup};
use crate::editor::inline::runs::pieces;
use crate::render::{Context, Node, Page, Privacy, Run};

fn parse(source: &str) -> Markup {
    Markup::parse(source, &Context::default())
}

fn shown(source: &str, cursor: Option<usize>) -> String {
    Display::build(source, &parse(source), cursor).text
}

#[test]
fn heading_markers_and_trailing_blank_lines_hide_until_touched() {
    let source = "## 標題 ##\n\n";
    assert_eq!(shown(source, None), "標題");
    assert_eq!(shown(source, Some(4)), "標題");
    assert_eq!(shown(source, Some(3)), "## 標題");
    assert_eq!(shown(source, Some(source.len())), "標題 ##\n\n");
}

#[test]
fn unplaced_display_reveals_nothing() {
    let source = "a **b** `c`";
    assert_eq!(shown(source, None), "a b c");
    assert_eq!(shown(source, Some(0)), "a b c");
    assert_eq!(shown(source, Some(2)), "a **b** c");
}

#[test]
fn soft_breaks_show_as_line_breaks_and_hide_their_indent() {
    assert_eq!(shown("ab\n   cd", None), "ab\ncd");
    assert_eq!(shown("ab\r\ncd", None), "ab\ncd");
    assert_eq!(shown("ab  \ncd", None), "ab\ncd");
}

#[test]
fn images_footnotes_and_html_stay_as_faded_source() {
    let source = "看 ![圖](a.png) 與[^1]和<b>x</b>";
    let markup = parse(source);
    assert_eq!(Display::build(source, &markup, None).text, source);
    let kinds: Vec<Kind> = markup.runs.iter().map(|run| run.style.kind).collect();
    assert!(kinds.contains(&Kind::Footnote));
    assert_eq!(
        kinds.iter().filter(|&&kind| kind == Kind::Faded).count(),
        3,
        "{kinds:?}"
    );
}

#[test]
fn links_collect_destinations_including_references() {
    let mut document = String::from("[甲](a.md) 和 [乙][ref]\n\n[ref]: b.md\n");
    let context = Context::from_document(&voile_core::document::Document::new(&document));
    document.truncate(document.find('\n').unwrap_or(document.len()));
    let markup = Markup::parse(&document, &context);
    assert_eq!(markup.links, vec!["a.md".to_owned(), "b.md".to_owned()]);
    let linked: Vec<_> = markup
        .runs
        .iter()
        .filter_map(|run| run.style.link.map(|link| (run.shown.as_str(), link)))
        .collect();
    assert_eq!(linked, vec![("甲", 0), ("乙", 1)]);
}

#[test]
fn strikethrough_and_nested_emphasis_style_their_text() {
    let source = "~~刪~~ ***粗斜***";
    let markup = parse(source);
    assert_eq!(shown(source, None), "刪 粗斜");
    assert!(markup.runs.iter().any(|run| run.style.strikethrough));
    assert!(
        markup
            .runs
            .iter()
            .any(|run| run.style.strong && run.style.emphasis)
    );
}

fn private_text(source: &str) -> Vec<String> {
    text_with(source, Privacy::Private)
}

fn text_with(source: &str, privacy: Privacy) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for run in parse(source).runs {
        if run.style.privacy == privacy {
            found.push(run.shown);
        }
    }
    found
}

#[test]
fn privacy_markers_hide_until_touched_like_bold() {
    let source = "帳號 >!pw!< 尾";
    let open = source.find(">!").unwrap();
    let close = source.find("!<").unwrap() + 2;
    assert_eq!(shown(source, None), "帳號 pw 尾");
    assert_eq!(shown(source, Some(open - 1)), "帳號 pw 尾");
    for at in [open, open + 2, open + 3, close] {
        assert_eq!(shown(source, Some(at)), source, "{at}");
    }
    assert_eq!(shown(source, Some(close + 1)), "帳號 pw 尾");
    assert_eq!(private_text(source), ["pw"]);
}

#[test]
fn a_line_starting_with_the_marker_is_private_but_a_heading_is_not() {
    assert_eq!(shown(">!pw!<", None), "pw");
    for heading in ["# >!a!<>!b!<", ">!a!<\n===", ">!a!<\n---"] {
        assert_eq!(private_text(heading), Vec::<String>::new());
        let text: String = parse(heading)
            .runs
            .into_iter()
            .map(|run| run.shown)
            .collect();
        assert!(heading.contains(&text), "{text:?}");
        assert!(text.starts_with(">!a!<"), "{text:?}");
    }
    assert_eq!(shown("# >!a!<>!b!<", None), ">!a!<>!b!<");
    assert_eq!(shown("`>!a!<` 和 >!b", None), ">!a!< 和 >!b");
    assert_eq!(private_text("`>!a!<` 和 >!b"), Vec::<String>::new());
}

#[test]
fn markers_that_do_not_work_are_exposed_until_fixed() {
    let exposed = |source: &str| text_with(source, Privacy::Exposed).concat();
    assert_eq!(exposed("密碼 >!pw 尾\n下一行"), ">!pw 尾");
    assert_eq!(exposed("密碼 >!pw!< 尾\n下一行"), "");
    assert_eq!(exposed("# 主機 >!pw!< 尾"), ">!pw!<");
    assert_eq!(exposed(">!pw!<\n---"), ">!pw!<");
    assert_eq!(exposed(r"\>!pw 與 `>!pw`"), "");
    let source = "密碼 >!**粗** 尾";
    let display = Display::build(source, &parse(source), Some("密碼 >!**".len()));
    let shown: String = pieces(&display, false)
        .into_iter()
        .filter(|piece| piece.run.privacy == Privacy::Exposed)
        .map(|piece| piece.run.text)
        .collect();
    assert_eq!(shown, ">!**粗** 尾");
}

#[test]
fn styles_inside_and_around_privacy_reveal_together() {
    let inside = ">!a **b** `c`!< d **e**";
    assert_eq!(shown(inside, None), "a b c d e");
    assert_eq!(shown(inside, Some(2)), ">!a **b** `c`!< d e");
    assert_eq!(private_text(inside), ["a ", "b", " ", "c"]);
    let around = "x **a >!b!<** y";
    assert_eq!(shown(around, Some(4)), around);
    assert_eq!(shown(around, None), "x a b y");
    let crossing = ">!a **b!< c** d";
    assert_eq!(shown(crossing, None), "a b c d");
    assert_eq!(shown(crossing, Some(0)), crossing);
    assert_eq!(shown(crossing, Some(crossing.len() - 2)), crossing);
}

#[test]
fn control_characters_in_the_text_stay_editable() {
    let source = "a\u{91}b >!c!<";
    let markup = parse(source);
    assert!(markup.runs.iter().all(|run| run.is_verbatim(source)));
    assert_eq!(private_text(source), ["c"]);
}

#[test]
fn private_text_matches_the_rendered_page() {
    for source in [
        "帳號 >!pw *斜* `碼`!<，>!二!<。",
        ">!a **b!< c** d",
        "[>!連結!<](a.md) **粗 >!pw!<**",
        "`>!` 是語法 >!a\\*b &amp; c!<",
        "# 主機 >!a **b!< c** `>!d!<`",
        "# 帳密>!pw!<b>x",
        ">!pw!<\n===",
        "密碼 >!a **b** `c` &amp; d  \n下一行 >!e!< 和 >!f",
        "# 主機 >!pw ##",
        "帳號\n>!pw!< 尾\n---",
    ] {
        let page = Page::new(
            &voile_core::document::Document::new(source),
            &crate::theme::theme(false),
        );
        let [Node::Paragraph(rendered) | Node::Heading { text: rendered, .. }] = page.nodes(0)
        else {
            panic!("應為段落或標題");
        };
        let display = Display::build(source, &parse(source), None);
        let edited = pieces(&display, false);
        let letters = |runs: Vec<&Run>| -> Vec<(char, Privacy)> {
            runs.into_iter()
                .flat_map(|run| {
                    run.text
                        .chars()
                        .map(|letter| if letter == '\n' { ' ' } else { letter })
                        .map(|letter| (letter, run.privacy))
                })
                .collect()
        };
        assert_eq!(
            letters(edited.iter().map(|piece| &piece.run).collect()),
            letters(rendered.iter().collect()),
            "{source}"
        );
    }
}
