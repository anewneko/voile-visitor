use std::ops::Range;

use iced::Color;

use super::font::Face;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Heading {
        level: u8,
        text: Vec<Run>,
    },
    Paragraph(Vec<Run>),
    Code(Code),
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Quote(Vec<Node>),
    Rule,
    Table(Table),
    Footnote {
        number: usize,
        body: Vec<Node>,
    },
    Raw(Code),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Run {
    pub text: String,
    pub face: Face,
    pub accent: bool,
    pub mark: Mark,
    pub link: Option<usize>,
    pub strikethrough: bool,
    pub highlight: Highlight,
    pub privacy: Privacy,
    pub source: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Highlight {
    #[default]
    None,
    Match,
    Current,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Privacy {
    #[default]
    None,
    Private,
    Exposed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    Plain,
    Code { first: bool, last: bool },
    Faded,
    FootnoteReference,
    Image(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListItem {
    pub task: Option<bool>,
    pub marker: Option<usize>,
    pub body: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alignment {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Table {
    pub alignments: Vec<Alignment>,
    pub header: Vec<Vec<Run>>,
    pub rows: Vec<Vec<Vec<Run>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Code {
    pub language: Option<String>,
    pub text: String,
    pub runs: Vec<CodeRun>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CodeRun {
    pub range: Range<usize>,
    pub face: Face,
    pub color: Option<Color>,
    pub highlight: Highlight,
}

#[cfg(test)]
impl Node {
    pub(crate) fn plain_text(&self) -> String {
        let mut text = String::new();
        self.collect_text(&mut text);
        text
    }

    fn collect_text(&self, out: &mut String) {
        let push_runs = |runs: &[Run], out: &mut String| {
            for run in runs {
                out.push_str(&run.text);
            }
        };
        match self {
            Node::Heading { text, .. } | Node::Paragraph(text) => push_runs(text, out),
            Node::Code(code) | Node::Raw(code) => out.push_str(&code.text),
            Node::List { items, .. } => {
                for item in items {
                    for node in &item.body {
                        node.collect_text(out);
                    }
                }
            }
            Node::Quote(body) | Node::Footnote { body, .. } => {
                for node in body {
                    node.collect_text(out);
                }
            }
            Node::Rule => {}
            Node::Table(table) => {
                for cell in table.header.iter().chain(table.rows.iter().flatten()) {
                    push_runs(cell, out);
                }
            }
        }
    }
}
