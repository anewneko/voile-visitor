use voile_core::document::{Document, SourceRange};

use crate::render::Page;
use crate::render::marks::MarkTarget;
use crate::render::model::{Highlight, Mark, Node, Run};

fn terms(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn runs(page: &Page, block: usize) -> Vec<Run> {
    match &page.shown_nodes(block)[0] {
        Node::Paragraph(runs) | Node::Heading { text: runs, .. } => runs.clone(),
        other => panic!("應為段落或標題：{other:?}"),
    }
}

fn marked(runs: &[Run]) -> Vec<(String, Highlight)> {
    runs.iter()
        .filter(|run| run.highlight != Highlight::None)
        .map(|run| (run.text.clone(), run.highlight))
        .collect()
}

#[test]
fn marks_follow_the_rendered_text_across_runs_and_keep_styles() {
    let document = Document::new("**粗**體和粗體，[粗體連結](a.md)\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    page.set_marks(&terms(&["粗體"]), None);
    let shown = runs(&page, 0);
    assert_eq!(
        shown
            .iter()
            .map(|run| run.text.as_str())
            .collect::<String>(),
        "粗體和粗體，粗體連結"
    );
    assert_eq!(
        marked(&shown),
        [
            ("粗".to_owned(), Highlight::Match),
            ("體".to_owned(), Highlight::Match),
            ("粗體".to_owned(), Highlight::Match),
            ("粗體".to_owned(), Highlight::Match),
        ]
    );
    let link = shown.iter().find(|run| run.text == "連結").unwrap();
    assert!(link.link.is_some());
    assert_eq!(link.highlight, Highlight::None);
    assert!(
        shown
            .iter()
            .rfind(|run| run.text == "粗體")
            .unwrap()
            .link
            .is_some()
    );
}

#[test]
fn the_current_occurrence_is_marked_differently() {
    let source = "# 書庫\n\n書庫甲，書庫乙。\n";
    let document = Document::new(source);
    let mut page = Page::new(&document, &crate::theme::theme(false));
    let words = terms(&["書庫"]);
    let second = source.rfind("書庫").unwrap();
    let target =
        MarkTarget::locate(&document, &words, SourceRange::new(second, second + 6)).unwrap();
    assert_eq!(target, MarkTarget { block: 1, nth: 1 });
    page.set_marks(&words, Some(target));
    assert_eq!(
        marked(&runs(&page, 0)),
        [("書庫".to_owned(), Highlight::Match)]
    );
    assert_eq!(
        marked(&runs(&page, 1)),
        [
            ("書庫".to_owned(), Highlight::Match),
            ("書庫".to_owned(), Highlight::Current),
        ]
    );
}

#[test]
fn inline_and_block_code_are_marked_without_breaking_code_edges() {
    let source = "前 `let index = 1;` 後\n\n```rust\nfn index() {}\n```\n";
    let mut page = Page::new(&Document::new(source), &crate::theme::theme(false));
    page.set_marks(&terms(&["index"]), None);
    let shown = runs(&page, 0);
    let code: Vec<(String, Mark)> = shown
        .iter()
        .filter(|run| matches!(run.mark, Mark::Code { .. }))
        .map(|run| (run.text.clone(), run.mark))
        .collect();
    assert_eq!(
        code,
        [
            (
                "let ".to_owned(),
                Mark::Code {
                    first: true,
                    last: false
                }
            ),
            (
                "index".to_owned(),
                Mark::Code {
                    first: false,
                    last: false
                }
            ),
            (
                " = 1;".to_owned(),
                Mark::Code {
                    first: false,
                    last: true
                }
            ),
        ]
    );
    let Node::Code(block) = &page.shown_nodes(1)[0] else {
        panic!("應為程式碼區塊");
    };
    let hits: Vec<&str> = block
        .runs
        .iter()
        .filter(|run| run.highlight == Highlight::Match)
        .map(|run| &block.text[run.range.clone()])
        .collect();
    assert_eq!(hits, ["index"]);
}

#[test]
fn marks_survive_theme_changes_and_sync_and_can_be_cleared() {
    let mut document = Document::new("甲段落\n\n乙段落\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    page.set_marks(&terms(&["段落"]), None);
    page.set_theme(&crate::theme::theme(true));
    assert_eq!(marked(&runs(&page, 1)).len(), 1);
    document.set_source("甲段落\n\n乙段落，又一個段落\n".to_owned());
    page.sync(&document);
    assert_eq!(marked(&runs(&page, 1)).len(), 2);
    assert!(page.has_marks());
    page.clear_marks();
    assert!(!page.has_marks());
    assert_eq!(page.shown_nodes(1), page.nodes(1));
    assert_eq!(marked(&runs(&page, 0)), []);
}

#[test]
fn blocks_without_matches_share_the_parsed_nodes() {
    let document = Document::new("甲\n\n乙\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    page.set_marks(&terms(&["乙"]), None);
    assert!(std::ptr::eq(page.shown_nodes(0), page.nodes(0)));
    assert!(!std::ptr::eq(page.shown_nodes(1), page.nodes(1)));
    page.set_marks(&[], None);
    assert!(!page.has_marks());
}

#[test]
fn mark_targets_count_hits_per_block_and_the_current_one_moves() {
    let document = Document::new("詞與詞\n\n沒有\n\n```\n詞\n```\n");
    let mut page = Page::new(&document, &crate::theme::theme(false));
    page.set_marks(&terms(&["詞"]), None);
    assert_eq!(
        page.mark_targets(),
        [
            MarkTarget { block: 0, nth: 0 },
            MarkTarget { block: 0, nth: 1 },
            MarkTarget { block: 2, nth: 0 },
        ]
    );
    page.set_current_mark(Some(MarkTarget { block: 0, nth: 1 }));
    assert_eq!(
        marked(&runs(&page, 0)),
        [
            ("詞".to_owned(), Highlight::Match),
            ("詞".to_owned(), Highlight::Current),
        ]
    );
    page.set_current_mark(Some(MarkTarget { block: 2, nth: 0 }));
    assert!(
        marked(&runs(&page, 0))
            .iter()
            .all(|(_, highlight)| *highlight == Highlight::Match)
    );
    let before = page.revision();
    page.sync(&Document::new("詞\n"));
    assert_ne!(page.revision(), before);
    assert_eq!(page.mark_targets().len(), 1);
}
