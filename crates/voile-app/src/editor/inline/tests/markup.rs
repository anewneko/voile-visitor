use crate::editor::inline::display::Display;
use crate::editor::inline::markup::{Decoration, Kind, Markup};
use crate::render::Context;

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
fn strikethrough_and_emphasis_record_their_outer_ranges() {
    let source = "~~刪~~ ***粗斜***";
    let markup = parse(source);
    assert_eq!(shown(source, None), "刪 粗斜");
    assert!(markup.runs.iter().any(|run| run.style.strikethrough));
    assert_eq!(markup.outers(Decoration::Strikethrough), vec![0..7]);
    let bold = markup.outers(Decoration::Strong);
    let italic = markup.outers(Decoration::Emphasis);
    assert_eq!(bold.len() + italic.len(), 2);
}
