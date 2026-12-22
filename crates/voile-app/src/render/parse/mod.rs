mod image;
mod inline;

use pulldown_cmark::{
    Alignment as CmarkAlignment, BrokenLink, CodeBlockKind, CowStr, Event, Parser, Tag, TagEnd,
};
use voile_core::document::BlockKind;
use voile_core::privacy;

use super::context::{self, Context};
use super::highlight;
use super::model::{Alignment, ListItem, Node, Run, Table};
use super::picture::ImageSpec;
use image::is_line_break;
use inline::Inlines;

const MAX_DEPTH: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Parsed {
    pub nodes: Vec<Node>,
    pub links: Vec<String>,
    pub images: Vec<ImageSpec>,
}

pub(crate) fn parse(text: &str, kind: BlockKind, context: &Context, dark: bool) -> Parsed {
    match kind {
        BlockKind::Html => {
            image::html(text, Builder::new(context, dark)).unwrap_or_else(|| raw(text))
        }
        BlockKind::Frontmatter | BlockKind::LinkDefinitions | BlockKind::Other => raw(text),
        _ => markdown(text, kind, context, dark),
    }
}

fn raw(text: &str) -> Parsed {
    Parsed {
        nodes: vec![Node::Raw(highlight::raw(highlight::normalize_code_text(
            text,
        )))],
        links: Vec::new(),
        images: Vec::new(),
    }
}

fn markdown(text: &str, kind: BlockKind, context: &Context, dark: bool) -> Parsed {
    let callback = |link: BrokenLink<'_>| {
        context
            .reference(&link.reference)
            .map(|dest| (CowStr::from(dest.to_owned()), CowStr::from("")))
    };
    let marked = privacy::mark_private(text);
    let parser =
        Parser::new_with_broken_link_callback(&marked, context::options(kind), Some(callback));
    let mut builder = Builder::new(context, dark);
    for (event, range) in parser.into_offset_iter() {
        if matches!(event, Event::TaskListMarker(_)) {
            builder.marker = text
                .get(range.clone())
                .and_then(|mark| mark.find('['))
                .map(|open| range.start + open + 1);
        }
        let exact = matches!(&event, Event::Text(piece) if marked.get(range.clone()) == Some(piece.as_ref()));
        builder.inlines.locate(range, exact);
        builder.event(event);
    }
    builder.finish()
}

enum Frame {
    Root,
    Quote,
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Item {
        task: Option<bool>,
        marker: Option<usize>,
    },
    Footnote {
        number: usize,
    },
    Flattened,
}

struct TableState {
    alignments: Vec<Alignment>,
    header: Vec<Vec<Run>>,
    rows: Vec<Vec<Vec<Run>>>,
    row: Vec<Vec<Run>>,
}

struct Builder<'a> {
    context: &'a Context,
    dark: bool,
    links: Vec<String>,
    frames: Vec<(Frame, Vec<Node>)>,
    inlines: Inlines,
    heading: Option<u8>,
    code: Option<(Option<String>, String)>,
    html: Option<String>,
    table: Option<TableState>,
    marker: Option<usize>,
    image: Option<ImageSpec>,
    image_depth: usize,
    images: Vec<ImageSpec>,
}

impl<'a> Builder<'a> {
    fn new(context: &'a Context, dark: bool) -> Self {
        Self {
            context,
            dark,
            links: Vec::new(),
            frames: vec![(Frame::Root, Vec::new())],
            inlines: Inlines::default(),
            heading: None,
            code: None,
            html: None,
            table: None,
            marker: None,
            image: None,
            image_depth: 0,
            images: Vec::new(),
        }
    }

    fn event(&mut self, event: Event<'_>) {
        if self.alt_text(&event) {
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                if let Some((_, code)) = &mut self.code {
                    code.push_str(&text);
                } else {
                    self.inlines.text(&text);
                }
            }
            Event::Code(text) => self.inlines.code(&text),
            Event::Html(html) => {
                if let Some(block) = &mut self.html {
                    block.push_str(&html);
                }
            }
            Event::InlineHtml(html) => {
                if is_line_break(&html) {
                    self.inlines.hard_break();
                } else if !self.inline_html_image(&html) {
                    self.inlines.faded(&html);
                }
            }
            Event::FootnoteReference(label) => match self.context.footnote(&label) {
                Some(number) => self.inlines.footnote_reference(&format!("[{number}]")),
                None => self.inlines.text(&format!("[^{label}]")),
            },
            Event::SoftBreak => self.inlines.soft_break(),
            Event::HardBreak => self.inlines.hard_break(),
            Event::Rule => {
                self.flush_paragraph();
                self.push_node(Node::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some((Frame::Item { task, marker }, _)) = self.frames.last_mut() {
                    *task = Some(done);
                    *marker = self.marker.take();
                }
            }
            Event::InlineMath(_) | Event::DisplayMath(_) => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.flush_paragraph(),
            Tag::Heading { level, .. } => {
                self.flush_paragraph();
                self.heading = Some(level as u8);
                self.inlines.strong += 1;
                self.inlines.heading = true;
            }
            Tag::BlockQuote(_) => self.open(Frame::Quote),
            Tag::List(start) => self.open(Frame::List {
                start,
                items: Vec::new(),
            }),
            Tag::Item => {
                self.flush_paragraph();
                let frame = match self.frames.last() {
                    Some((Frame::List { .. }, _)) => Frame::Item {
                        task: None,
                        marker: None,
                    },
                    _ => Frame::Flattened,
                };
                self.frames.push((frame, Vec::new()));
            }
            Tag::FootnoteDefinition(label) => {
                let number = self.context.footnote(&label).unwrap_or_default();
                self.open(Frame::Footnote { number });
            }
            Tag::CodeBlock(kind) => {
                self.flush_paragraph();
                let language = match kind {
                    CodeBlockKind::Fenced(info) if !info.trim().is_empty() => {
                        Some(info.trim().to_owned())
                    }
                    _ => None,
                };
                self.code = Some((language, String::new()));
            }
            Tag::HtmlBlock => {
                self.flush_paragraph();
                self.html = Some(String::new());
            }
            Tag::Table(alignments) => {
                self.flush_paragraph();
                self.table = Some(TableState {
                    alignments: alignments.into_iter().map(alignment).collect(),
                    header: Vec::new(),
                    rows: Vec::new(),
                    row: Vec::new(),
                });
            }
            Tag::Emphasis => self.inlines.emphasis += 1,
            Tag::Strong | Tag::TableHead => self.inlines.strong += 1,
            Tag::Strikethrough => self.inlines.strikethrough += 1,
            Tag::Link { dest_url, .. } => {
                self.links.push(dest_url.into_string());
                self.inlines.links.push(self.links.len() - 1);
            }
            Tag::Image { dest_url, .. } => self.open_image(&dest_url),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush_paragraph(),
            TagEnd::Heading(_) => {
                self.inlines.strong = self.inlines.strong.saturating_sub(1);
                self.inlines.heading = false;
                let text = self.inlines.take();
                let level = self.heading.take().unwrap_or(1);
                self.push_node(Node::Heading { level, text });
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::FootnoteDefinition => {
                self.close();
            }
            TagEnd::CodeBlock => {
                if let Some((language, text)) = self.code.take() {
                    let text = highlight::normalize_code_text(&text);
                    self.push_node(Node::Code(highlight::code(language, text, self.dark)));
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    let node = match self.html_block_images(&html) {
                        Some(runs) => Node::Paragraph(runs),
                        None => Node::Raw(highlight::raw(highlight::normalize_code_text(&html))),
                    };
                    self.push_node(node);
                }
            }
            TagEnd::TableHead => {
                self.inlines.strong = self.inlines.strong.saturating_sub(1);
                if let Some(table) = &mut self.table {
                    table.header = std::mem::take(&mut table.row);
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.row);
                    table.rows.push(row);
                }
            }
            TagEnd::TableCell => {
                let cell = self.inlines.take();
                if let Some(table) = &mut self.table {
                    table.row.push(cell);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.push_node(Node::Table(Table {
                        alignments: table.alignments,
                        header: table.header,
                        rows: table.rows,
                    }));
                }
            }
            TagEnd::Emphasis => self.inlines.emphasis = self.inlines.emphasis.saturating_sub(1),
            TagEnd::Strong => self.inlines.strong = self.inlines.strong.saturating_sub(1),
            TagEnd::Strikethrough => {
                self.inlines.strikethrough = self.inlines.strikethrough.saturating_sub(1);
            }
            TagEnd::Link => {
                let _ = self.inlines.links.pop();
            }
            TagEnd::Image => self.close_image(),
            _ => {}
        }
    }

    fn depth(&self) -> usize {
        self.frames
            .iter()
            .filter(|(frame, _)| !matches!(frame, Frame::Flattened))
            .count()
    }

    fn open(&mut self, frame: Frame) {
        self.flush_paragraph();
        let frame = if self.depth() > MAX_DEPTH {
            Frame::Flattened
        } else {
            frame
        };
        self.frames.push((frame, Vec::new()));
    }

    fn close(&mut self) {
        self.flush_paragraph();
        if self.frames.len() <= 1 {
            return;
        }
        let Some((frame, nodes)) = self.frames.pop() else {
            return;
        };
        match frame {
            Frame::Root => self.frames.push((Frame::Root, nodes)),
            Frame::Quote => self.push_node(Node::Quote(nodes)),
            Frame::List { start, items } => self.push_node(Node::List { start, items }),
            Frame::Item { task, marker } => {
                if let Some((Frame::List { items, .. }, _)) = self.frames.last_mut() {
                    items.push(ListItem {
                        task,
                        marker,
                        body: nodes,
                    });
                }
            }
            Frame::Footnote { number } => self.push_node(Node::Footnote {
                number,
                body: nodes,
            }),
            Frame::Flattened => {
                for node in nodes {
                    self.push_node(node);
                }
            }
        }
    }

    fn push_node(&mut self, node: Node) {
        match self.frames.last_mut() {
            Some((Frame::List { items, .. }, _)) => match items.last_mut() {
                Some(item) => item.body.push(node),
                None => items.push(ListItem {
                    task: None,
                    marker: None,
                    body: vec![node],
                }),
            },
            Some((_, nodes)) => nodes.push(node),
            None => self.frames.push((Frame::Root, vec![node])),
        }
    }

    fn flush_paragraph(&mut self) {
        if self.inlines.is_empty() || self.table.is_some() || self.heading.is_some() {
            return;
        }
        let runs = self.inlines.take();
        self.push_node(Node::Paragraph(runs));
    }

    fn finish(mut self) -> Parsed {
        self.flush_paragraph();
        while self.frames.len() > 1 {
            self.close();
        }
        let nodes = self.frames.pop().map_or_default(|(_, nodes)| nodes);
        Parsed {
            nodes,
            links: self.links,
            images: self.images,
        }
    }
}

fn alignment(alignment: CmarkAlignment) -> Alignment {
    match alignment {
        CmarkAlignment::None | CmarkAlignment::Left => Alignment::Left,
        CmarkAlignment::Center => Alignment::Center,
        CmarkAlignment::Right => Alignment::Right,
    }
}
