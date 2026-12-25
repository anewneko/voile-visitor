mod blocks;
mod colors;
mod copy_button;
mod exposed;
mod fonts;
mod images;
mod inlines;
mod interface_fonts;
mod leaks;
mod marks;
mod page;
mod position;
mod private;
mod snapshot;
mod ui;
mod zoom;

pub(crate) const SAMPLE: &str = include_str!("../../../tests/fixtures/showcase.md");

use voile_core::document::Document;

use super::Page;
use super::model::{Node, Run};

fn page(source: &str) -> Page {
    Page::new(&Document::new(source), &crate::theme::theme(false))
}

fn only_node(source: &str) -> Node {
    let page = page(source);
    assert_eq!(page.len(), 1, "應只有一個區塊：{source:?}");
    let nodes = page.nodes(0);
    assert_eq!(nodes.len(), 1, "區塊應只有一個節點：{nodes:?}");
    nodes[0].clone()
}

fn paragraph_runs(source: &str) -> Vec<Run> {
    match only_node(source) {
        Node::Paragraph(runs) => runs,
        other => panic!("應為段落：{other:?}"),
    }
}

fn text_of(runs: &[Run]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}
