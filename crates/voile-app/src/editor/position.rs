use iced::advanced::text::Renderer;
use iced::widget::text_editor::{Content, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineSpan {
    pub start: usize,
    pub text: usize,
    pub ending: usize,
}

pub(crate) fn lines<R: Renderer>(content: &Content<R>) -> Vec<LineSpan> {
    let mut start = 0;
    content
        .lines()
        .map(|line| {
            let span = LineSpan {
                start,
                text: line.text.len(),
                ending: line.ending.as_str().len(),
            };
            start += span.text + span.ending;
            span
        })
        .collect()
}

pub(crate) fn lines_of(text: &str) -> Vec<LineSpan> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        let ending = match (bytes[index], bytes.get(index + 1)) {
            (b'\r', Some(b'\n')) => 2,
            (b'\r' | b'\n', _) => 1,
            _ => 0,
        };
        if ending == 0 {
            index += 1;
            continue;
        }
        spans.push(LineSpan {
            start,
            text: index - start,
            ending,
        });
        index += ending;
        start = index;
    }
    spans.push(LineSpan {
        start,
        text: text.len() - start,
        ending: 0,
    });
    spans
}

pub(crate) fn offset_of(lines: &[LineSpan], position: Position) -> usize {
    match lines.get(position.line) {
        Some(line) => line.start + position.column.min(line.text),
        None => lines.last().map_or(0, |line| line.start + line.text),
    }
}

pub(crate) fn position_at(lines: &[LineSpan], offset: usize) -> Position {
    let index = lines
        .partition_point(|line| line.start <= offset)
        .saturating_sub(1);
    let Some(line) = lines.get(index) else {
        return Position { line: 0, column: 0 };
    };
    Position {
        line: index,
        column: (offset - line.start).min(line.text),
    }
}

pub(crate) fn end_of(lines: &[LineSpan]) -> Position {
    lines
        .last()
        .map_or(Position { line: 0, column: 0 }, |line| Position {
            line: lines.len() - 1,
            column: line.text,
        })
}

pub(crate) fn char_column(text: &str, column: usize) -> usize {
    text.get(..column)
        .map_or_else(|| text.chars().count(), |head| head.chars().count())
}

pub(crate) fn byte_column(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(index, _)| index)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Diff {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

impl Diff {
    pub(crate) fn follow(self, at: usize) -> usize {
        if at >= self.old_end {
            at - self.old_end + self.new_end
        } else {
            at.min(self.start)
        }
    }
}

pub(crate) fn diff(old: &str, new: &str) -> Diff {
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let room = old.len().min(new.len()) - prefix;
    let mut suffix = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - suffix) {
        suffix -= 1;
    }
    Diff {
        start: prefix,
        old_end: old.len() - suffix,
        new_end: new.len() - suffix,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(text: &str) -> Vec<LineSpan> {
        lines(&Content::<iced::Renderer>::with_text(text))
    }

    #[test]
    fn content_text_round_trips_every_line_ending() {
        for text in [
            "",
            "a",
            "a\n",
            "a\r\nb\r\n",
            "a\rb",
            "\n\n",
            "中文\n\nb",
            "x\r\n\r\n",
        ] {
            assert_eq!(Content::<iced::Renderer>::with_text(text).text(), text);
            let total: usize = spans(text).iter().map(|line| line.text + line.ending).sum();
            assert_eq!(total, text.len(), "{text:?}");
            assert_eq!(lines_of(text), spans(text), "{text:?}");
        }
    }

    #[test]
    fn offsets_and_positions_convert_both_ways() {
        let text = "ab\r\n中文\rx\n";
        let lines = spans(text);
        assert_eq!(lines.len(), 4);
        for (offset, line, column) in [(0, 0, 0), (2, 0, 2), (4, 1, 0), (10, 1, 6), (11, 2, 0)] {
            let position = Position { line, column };
            assert_eq!(position_at(&lines, offset), position, "{offset}");
            assert_eq!(offset_of(&lines, position), offset);
        }
        assert_eq!(position_at(&lines, 3), Position { line: 0, column: 2 });
        assert_eq!(end_of(&lines), Position { line: 3, column: 0 });
        assert_eq!(offset_of(&lines, end_of(&lines)), text.len());
        assert_eq!(position_at(&spans(""), 0), Position { line: 0, column: 0 });
    }

    #[test]
    fn columns_convert_between_bytes_and_characters() {
        assert_eq!(char_column("中文ab", 6), 2);
        assert_eq!(byte_column("中文ab", 3), 7);
        assert_eq!(byte_column("中文", 5), 6);
    }

    #[test]
    fn diff_keeps_character_boundaries() {
        assert_eq!(
            diff("中文", "中又文"),
            Diff {
                start: 3,
                old_end: 3,
                new_end: 6
            }
        );
        assert_eq!(
            diff("aaa", "aa"),
            Diff {
                start: 2,
                old_end: 3,
                new_end: 2
            }
        );
        let changed = diff("中", "丫");
        assert_eq!((changed.start, changed.old_end, changed.new_end), (0, 3, 3));
        assert_eq!(diff("ab", "ab").start, 2);
    }
}
