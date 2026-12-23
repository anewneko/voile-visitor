use iced::advanced::text::Renderer;
use iced::widget::text_editor::{Action, Content, Cursor, Motion, Position};
use voile_core::document::SourceRange;

use crate::render::word_around;

pub(super) fn word_at(source: &str, at: usize) -> Option<SourceRange> {
    let word = word_around(source, at, false);
    (word.start < at && at < word.end).then(|| word.into())
}

pub(super) fn perform<R: Renderer>(content: &mut Content<R>, action: Action) {
    let (motion, select) = match action {
        Action::Move(motion @ (Motion::WordLeft | Motion::WordRight)) => (motion, false),
        Action::Select(motion @ (Motion::WordLeft | Motion::WordRight)) => (motion, true),
        other => {
            content.perform(other);
            return;
        }
    };
    let before = content.cursor();
    content.perform(action);
    if !select && before.selection.is_some() {
        return;
    }
    let after = content.cursor();
    let column = {
        let Some(line) = content.line(after.position.line) else {
            return;
        };
        if motion == Motion::WordLeft {
            run_start(&line.text, after.position.column)
        } else {
            run_end(&line.text, after.position.column)
        }
    };
    if column == after.position.column {
        return;
    }
    let position = Position {
        line: after.position.line,
        column,
    };
    let anchor = select.then(|| after.selection.unwrap_or(after.position));
    let selection = anchor.filter(|anchor| *anchor != position);
    if selection.is_none() && after.selection.is_some() {
        content.perform(Action::Move(Motion::Left));
    }
    content.move_to(Cursor {
        position,
        selection,
    });
}

fn run_start(text: &str, column: usize) -> usize {
    let at_cjk = text
        .get(column..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(is_cjk);
    if !at_cjk {
        return column;
    }
    text[..column]
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_cjk(c))
        .last()
        .map_or(column, |(index, _)| index)
}

fn run_end(text: &str, column: usize) -> usize {
    let after_cjk = text
        .get(..column)
        .and_then(|head| head.chars().next_back())
        .is_some_and(is_cjk);
    if !after_cjk {
        return column;
    }
    text[column..]
        .char_indices()
        .find(|&(_, c)| !is_cjk(c))
        .map_or(text.len(), |(index, _)| column + index)
}

pub(crate) fn is_cjk(c: char) -> bool {
    matches!(
        c,
        '\u{3005}'
            | '\u{3007}'
            | '\u{3040}'..='\u{30FA}'
            | '\u{30FC}'..='\u{30FF}'
            | '\u{3100}'..='\u{312F}'
            | '\u{31A0}'..='\u{31BF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{3FFFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_at_a_caret_needs_the_caret_strictly_inside() {
        let word = |at| word_at("ab cd", at).map(|word| (word.start, word.end));
        assert_eq!(word(4), Some((3, 5)));
        assert_eq!(word(1), Some((0, 2)));
        assert_eq!([word(0), word(2), word(3), word(5)], [None; 4]);
    }

    #[test]
    fn runs_of_chinese_extend_to_punctuation_or_spaces() {
        let text = "今天很開心，hello 世界";
        let comma = text.find('，').unwrap();
        let open = text.find('開').unwrap();
        assert_eq!(run_start(text, open), 0);
        assert_eq!(run_end(text, open), comma);
        let world = text.find('世').unwrap();
        assert_eq!(run_end(text, world + '世'.len_utf8()), text.len());
    }

    #[test]
    fn letters_digits_and_punctuation_are_left_alone() {
        let text = "abc 123，中文";
        assert_eq!(run_start(text, 1), 1);
        assert_eq!(run_end(text, 2), 2);
        let comma = text.find('，').unwrap();
        assert_eq!(run_start(text, comma), comma);
        assert_eq!(
            run_end(text, comma + '，'.len_utf8()),
            comma + '，'.len_utf8()
        );
    }

    #[test]
    fn kana_and_extension_ideographs_count_as_chinese() {
        assert!(is_cjk('ひ') && is_cjk('カ') && is_cjk('ー') && is_cjk('𠀀') && is_cjk('々'));
        assert!(!is_cjk('・') && !is_cjk('，') && !is_cjk('。') && !is_cjk('Ａ') && !is_cjk('a'));
    }
}
