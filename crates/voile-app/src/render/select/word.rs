use std::ops::Range;

use crate::editor::is_cjk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Cjk,
    Word,
    Space,
    Other,
}

fn class(c: char) -> Class {
    if is_cjk(c) {
        Class::Cjk
    } else if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else if c.is_whitespace() && c != '\n' && c != '\r' {
        Class::Space
    } else {
        Class::Other
    }
}

fn is_line_break(c: char) -> bool {
    c == '\n' || c == '\r'
}

fn pointed(text: &str, offset: usize, leans_back: bool) -> Option<(usize, char)> {
    let offset = floor_boundary(text, offset);
    let after = text[offset..].chars().next().map(|c| (offset, c));
    let before = text[..offset]
        .char_indices()
        .next_back()
        .filter(|&(_, c)| !is_line_break(c));
    let after = after.filter(|&(_, c)| !is_line_break(c));
    if leans_back {
        before.or(after)
    } else {
        after.or(before)
    }
}

pub(super) fn around(text: &str, offset: usize, leans_back: bool) -> Range<usize> {
    let Some((at, c)) = pointed(text, offset, leans_back) else {
        let offset = floor_boundary(text, offset);
        return offset..offset;
    };
    let kind = class(c);
    let end = at + c.len_utf8();
    if kind == Class::Other {
        return at..end;
    }
    let start = text[..at]
        .char_indices()
        .rev()
        .take_while(|&(_, c)| class(c) == kind)
        .last()
        .map_or(at, |(index, _)| index);
    let end = text[end..]
        .char_indices()
        .find(|&(_, c)| class(c) != kind)
        .map_or(text.len(), |(index, _)| end + index);
    start..end
}

fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, offset: usize, leans_back: bool) -> &str {
        &text[around(text, offset, leans_back)]
    }

    #[test]
    fn a_run_of_chinese_is_one_word_up_to_punctuation_or_latin() {
        let text = "今天很開心，hello 世界abc";
        let open = text.find('開').unwrap();
        assert_eq!(word(text, open, false), "今天很開心");
        let world = text.find('世').unwrap();
        assert_eq!(word(text, world, false), "世界");
        assert_eq!(word(text, text.find('，').unwrap(), false), "，");
    }

    #[test]
    fn latin_words_digits_and_underscores_stay_together() {
        let text = "call foo_bar2 now";
        assert_eq!(word(text, 7, false), "foo_bar2");
        assert_eq!(word(text, 0, false), "call");
        assert_eq!(word(text, 4, false), " ");
    }

    #[test]
    fn the_affinity_picks_the_character_under_the_pointer() {
        let text = "abc def";
        assert_eq!(word(text, 3, true), "abc");
        assert_eq!(word(text, 3, false), " ");
        assert_eq!(word(text, 7, false), "def");
    }

    #[test]
    fn words_do_not_cross_line_breaks() {
        let text = "第一行\n第二行";
        let end = text.find('\n').unwrap();
        assert_eq!(word(text, end, false), "第一行");
        assert_eq!(word(text, end + 1, false), "第二行");
        assert_eq!(word("a\n\nb", 2, false), "");
    }

    #[test]
    fn offsets_inside_a_character_or_past_the_end_are_safe() {
        let text = "中文";
        assert_eq!(word(text, 1, false), "中文");
        assert_eq!(word(text, 99, true), "中文");
        assert_eq!(word("", 0, false), "");
    }
}
