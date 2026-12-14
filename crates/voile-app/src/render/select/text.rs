use crate::render::model::{Code, Node, Run, Table};

pub(crate) fn count(nodes: &[Node]) -> usize {
    nodes.iter().map(count_node).sum()
}

fn count_node(node: &Node) -> usize {
    match node {
        Node::Heading { .. } | Node::Paragraph(_) | Node::Code(_) | Node::Raw(_) => 1,
        Node::Rule => 0,
        Node::List { items, .. } => items.iter().map(|item| count(&item.body)).sum(),
        Node::Quote(body) | Node::Footnote { body, .. } => count(body),
        Node::Table(table) => table.header.len() * (table.rows.len() + 1),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chunk {
    pub text: String,
    pub same_row: bool,
}

pub(crate) fn plain_text(nodes: &[Node]) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    collect(nodes, &mut chunks);
    chunks
}

fn collect(nodes: &[Node], out: &mut Vec<Chunk>) {
    for node in nodes {
        match node {
            Node::Heading { text, .. } | Node::Paragraph(text) => {
                out.push(chunk(runs(text), false));
            }
            Node::Code(code) | Node::Raw(code) => out.push(chunk(code_text(code), false)),
            Node::Rule => {}
            Node::List { items, .. } => {
                for item in items {
                    collect(&item.body, out);
                }
            }
            Node::Quote(body) | Node::Footnote { body, .. } => collect(body, out),
            Node::Table(table) => cells(table, out),
        }
    }
}

fn cells(table: &Table, out: &mut Vec<Chunk>) {
    let columns = table.header.len();
    let mut row = |cells: &[Vec<Run>]| {
        for column in 0..columns {
            let text = cells
                .get(column)
                .map_or_else(String::new, |cell| runs(cell));
            out.push(chunk(text, column > 0));
        }
    };
    row(&table.header);
    for cells in &table.rows {
        row(cells);
    }
}

fn chunk(text: String, same_row: bool) -> Chunk {
    Chunk { text, same_row }
}

fn runs(runs: &[Run]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

fn code_text(code: &Code) -> String {
    code.runs
        .iter()
        .filter_map(|run| code.text.get(run.range.clone()))
        .collect()
}
