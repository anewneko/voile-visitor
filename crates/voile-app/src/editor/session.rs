use voile_core::document::{Block, Document, SourceRange};

const BOM: char = '\u{feff}';

pub(crate) fn settle(document: &Document, range: SourceRange, cursor: usize) -> SourceRange {
    let touches = |block: &&Block| {
        let span = block.range();
        if range.is_empty() {
            span.start <= range.start && range.start <= span.end
        } else {
            span.start < range.end && span.end > range.start
        }
    };
    let grown = document
        .blocks()
        .iter()
        .filter(touches)
        .fold(range, |grown, block| {
            SourceRange::new(
                grown.start.min(block.range().start),
                grown.end.max(block.range().end),
            )
        });
    let inside = contained(document, grown);
    if inside.len() < 2 {
        return grown;
    }
    let target = inside
        .iter()
        .find(|block| block.range().start <= cursor && cursor <= block.range().end)
        .or_else(|| {
            inside
                .iter()
                .rev()
                .find(|block| block.range().end <= cursor)
        })
        .unwrap_or(&inside[0])
        .range();
    SourceRange::new(target.start.min(cursor), target.end.max(cursor))
}

pub(crate) fn contained(document: &Document, range: SourceRange) -> &[Block] {
    let blocks = document.blocks();
    let first = blocks.partition_point(|block| block.range().start < range.start);
    let last = blocks.partition_point(|block| block.range().start < range.end);
    let inside = &blocks[first..last.max(first)];
    let complete = inside
        .iter()
        .take_while(|block| block.range().end <= range.end)
        .count();
    &inside[..complete]
}

pub(crate) fn previous_block(document: &Document, offset: usize) -> Option<&Block> {
    let blocks = document.blocks();
    let count = blocks.partition_point(|block| block.range().end <= offset);
    count.checked_sub(1).map(|index| &blocks[index])
}

pub(crate) fn next_block(document: &Document, offset: usize) -> Option<&Block> {
    let blocks = document.blocks();
    blocks.get(blocks.partition_point(|block| block.range().start < offset))
}

pub(crate) fn content_start(document: &Document) -> usize {
    if document.source().starts_with(BOM) {
        BOM.len_utf8()
    } else {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Join {
    pub gap: SourceRange,
    pub replacement: String,
}

pub(crate) fn join_backward(document: &Document, start: usize) -> Option<Join> {
    let from = previous_block(document, start)
        .map_or_else(|| content_start(document), |block| block.range().end);
    join(document, SourceRange::new(from.min(start), start))
}

pub(crate) fn join_forward(document: &Document, cursor: usize) -> Option<Join> {
    let to = next_block(document, cursor).map_or(cursor, |block| block.range().start);
    join(document, SourceRange::new(cursor, to))
}

fn join(document: &Document, gap: SourceRange) -> Option<Join> {
    let text = &document.source()[gap.to_range()];
    if text.is_empty() {
        return None;
    }
    let breaks = line_breaks(text);
    let replacement = match breaks.as_slice() {
        [first, _, ..] => (*first).to_owned(),
        _ => String::new(),
    };
    Some(Join { gap, replacement })
}

fn line_breaks(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut breaks = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let width = match (bytes[index], bytes.get(index + 1)) {
            (b'\r', Some(b'\n')) => 2,
            (b'\r' | b'\n', _) => 1,
            _ => 0,
        };
        if width > 0 {
            breaks.push(&text[index..index + width]);
            index += width;
        } else {
            index += 1;
        }
    }
    breaks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(document: &Document, text: &str) -> SourceRange {
        let start = document.source().find(text).expect("找得到文字");
        SourceRange::new(start, start + text.len())
    }

    fn slice(document: &Document, range: SourceRange) -> &str {
        &document.source()[range.to_range()]
    }

    #[test]
    fn split_paragraph_settles_on_the_cursor_block() {
        let document = Document::new("ab\n\ncd\n\nzz\n");
        let edited = range(&document, "ab\n\ncd");
        let settled = settle(&document, edited, edited.end);
        assert_eq!(slice(&document, settled), "cd");
        let settled = settle(&document, edited, 1);
        assert_eq!(slice(&document, settled), "ab");
        let settled = settle(&document, edited, 3);
        assert_eq!(slice(&document, settled), "ab\n");
    }

    #[test]
    fn unclosed_fence_grows_the_range() {
        let document = Document::new("x\n\n```\na\n\nb\n");
        let edited = range(&document, "```");
        let settled = settle(&document, edited, edited.end);
        assert!(slice(&document, settled).starts_with("```\na\n\nb"));
    }

    #[test]
    fn trailing_blank_lines_stay_in_the_range() {
        let document = Document::new("abc\n\n\nnext\n");
        let edited = range(&document, "abc\n\n");
        assert_eq!(settle(&document, edited, edited.end), edited);
    }

    #[test]
    fn empty_range_joins_the_block_it_touches() {
        let document = Document::new("abc\n\ndef\n");
        let start = document.source().find("def").unwrap();
        let settled = settle(&document, SourceRange::new(start, start), start);
        assert_eq!(slice(&document, settled), "def");
        let blank = SourceRange::new(4, 4);
        assert_eq!(settle(&document, blank, 4), blank);
    }

    #[test]
    fn neighbours_are_found_across_whitespace() {
        let document = Document::new("a\n\nb\n\nc");
        let b = range(&document, "b");
        assert_eq!(
            previous_block(&document, b.start).map(|x| x.range().start),
            Some(0)
        );
        assert_eq!(
            next_block(&document, b.end).map(|x| x.range().start),
            Some(document.source().len() - 1)
        );
        assert!(previous_block(&document, 0).is_none());
        assert_eq!(contained(&document, SourceRange::new(0, 4)).len(), 2);
    }

    fn joined(source: &str, backward: bool, at: &str) -> String {
        let mut document = Document::new(source);
        let start = document.source().find(at).unwrap();
        let join = if backward {
            join_backward(&document, start)
        } else {
            join_forward(&document, start)
        }
        .expect("有空白可以處理");
        document.replace_range(join.gap, &join.replacement).unwrap();
        document.source().to_owned()
    }

    #[test]
    fn backspace_joins_shrink_blank_lines_then_lines() {
        assert_eq!(joined("ab\n\ncd\n", true, "cd"), "ab\ncd\n");
        assert_eq!(joined("ab\n\n\n  \ncd\n", true, "cd"), "ab\ncd\n");
        assert_eq!(joined("# ab\ncd\n", true, "cd"), "# abcd\n");
        assert_eq!(joined("ab\r\n\r\ncd\r\n", true, "cd"), "ab\r\ncd\r\n");
        assert_eq!(joined("# H\n\ntext\n", true, "text"), "# H\ntext\n");
    }

    #[test]
    fn delete_joins_mirror_backspace() {
        assert_eq!(joined("ab\n\ncd\n", false, "\n\ncd"), "ab\ncd\n");
        assert_eq!(joined("ab\r\n\r\ncd", false, "\r\n\r\ncd"), "ab\r\ncd");
        assert_eq!(joined("# ab\r\ncd", false, "\r\ncd"), "# abcd");
    }

    #[test]
    fn nothing_to_join_without_whitespace() {
        let document = Document::new("ab");
        assert!(join_backward(&document, 0).is_none());
        assert!(join_forward(&document, 2).is_none());
        let bom = Document::new("\u{feff}ab");
        assert!(join_backward(&bom, 3).is_none());
    }
}
