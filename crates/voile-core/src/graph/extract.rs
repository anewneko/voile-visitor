use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use super::locate::{definition_destination, inline_destination};
use crate::document::{BlockKind, Document, SourceRange};

const BOM: &str = "\u{feff}";

/// 連結的種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// 一般連結 `[說明](目標)`。
    Link,
    /// 圖片 `![說明](目標)`。只在移動文件時改寫它的相對路徑，不列入反向連結與斷鏈。
    Image,
    /// 參考式連結的定義 `[名稱]: 目標`。使用它的 `[說明][名稱]` 不另外列出。
    Definition,
}

/// 文件中的一個連結（含圖片與參考式連結的定義）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// 種類。
    pub kind: LinkKind,
    /// 連結目標：處理過反斜線跳脫，但沒有做 `%` 解碼，可以直接交給
    /// [`crate::link::LinkTarget::resolve_in`]。和渲染層拿到的連結字串相同。
    pub dest: String,
    /// 整個連結在原文中的範圍（`[說明](目標)`，或定義的那一段）。
    pub span: SourceRange,
    /// 目標在原文中的範圍，不含 `<>`。找不到對應的原文時為 `None`，這種連結不會被改寫。
    pub dest_range: Option<SourceRange>,
    /// 目標是否以 `<...>` 包住。
    pub angled: bool,
}

/// 依原文順序列出文件中的連結、圖片與參考式連結的定義。
///
/// 跳過 frontmatter、程式碼與 HTML；自動連結（`<https://...>`）與使用參考定義的連結不列出。
pub fn links(document: &Document) -> Vec<Link> {
    let source = document.source();
    let start = content_start(document);
    let text = &source[start..];
    let parser = Parser::new_ext(text, options());
    let mut found: Vec<Link> = parser
        .reference_definitions()
        .iter()
        .filter(|(_, definition)| !definition.dest.is_empty())
        .map(|(_, definition)| {
            let located = definition_destination(text, definition.span.clone(), &definition.dest);
            build(
                LinkKind::Definition,
                &definition.dest,
                definition.span.clone(),
                located,
                start,
            )
        })
        .collect();
    let mut open: Vec<Frame> = Vec::new();
    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => open.push(Frame::new(LinkKind::Link, link_type, &dest_url, range)),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => open.push(Frame::new(LinkKind::Image, link_type, &dest_url, range)),
            Event::End(TagEnd::Link | TagEnd::Image) => {
                if let Some(frame) = open.pop() {
                    extend(&mut open, frame.span.end);
                    found.extend(frame.finish(text, start));
                }
            }
            _ => extend(&mut open, range.end),
        }
    }
    found.sort_by_key(|link| link.span.start);
    found
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
}

fn content_start(document: &Document) -> usize {
    match document.blocks().first() {
        Some(block) if block.kind() == BlockKind::Frontmatter => block.range().end,
        _ if document.source().starts_with(BOM) => BOM.len(),
        _ => 0,
    }
}

fn extend(open: &mut [Frame], end: usize) {
    if let Some(frame) = open.last_mut() {
        frame.inner_end = frame.inner_end.max(end);
    }
}

struct Frame {
    kind: LinkKind,
    inline: bool,
    dest: String,
    span: Range<usize>,
    inner_end: usize,
}

impl Frame {
    fn new(kind: LinkKind, link_type: LinkType, dest: &str, span: Range<usize>) -> Self {
        let opener = if kind == LinkKind::Image { 2 } else { 1 };
        Self {
            kind,
            inline: link_type == LinkType::Inline,
            dest: dest.to_owned(),
            inner_end: span.start + opener,
            span,
        }
    }

    fn finish(self, text: &str, offset: usize) -> Option<Link> {
        if !self.inline || self.dest.is_empty() {
            return None;
        }
        let located = inline_destination(text, self.inner_end, self.span.end, &self.dest);
        Some(build(self.kind, &self.dest, self.span, located, offset))
    }
}

fn build(
    kind: LinkKind,
    dest: &str,
    span: Range<usize>,
    located: Option<(Range<usize>, bool)>,
    offset: usize,
) -> Link {
    let shift = |range: Range<usize>| SourceRange::new(range.start + offset, range.end + offset);
    let angled = located.as_ref().is_some_and(|(_, angled)| *angled);
    Link {
        kind,
        dest: dest.to_owned(),
        span: shift(span),
        dest_range: located.map(|(range, _)| shift(range)),
        angled,
    }
}
