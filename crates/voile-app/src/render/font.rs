use std::ops::Range;

use iced::Font;
use iced::font::{Family, Style, Weight};

pub(crate) const BODY: Font = Font::with_name("Microsoft JhengHei");
const BODY_BOLD: Font = Font {
    weight: Weight::Bold,
    ..BODY
};
const LATIN_ITALIC: Font = Font {
    family: Family::Name("Segoe UI"),
    style: Style::Italic,
    ..Font::DEFAULT
};
const LATIN_BOLD_ITALIC: Font = Font {
    weight: Weight::Bold,
    ..LATIN_ITALIC
};
const CJK_EMPHASIS: Font = Font::with_name("PMingLiU");
pub(crate) const MONO: Font = Font::with_name("Consolas");
const MONO_BOLD: Font = Font {
    weight: Weight::Bold,
    ..MONO
};
const MONO_ITALIC: Font = Font {
    style: Style::Italic,
    ..MONO
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Face {
    Body,
    Bold,
    LatinItalic,
    LatinBoldItalic,
    CjkEmphasis,
    Mono,
    MonoBold,
    MonoItalic,
}

impl Face {
    pub(crate) fn font(self) -> Font {
        match self {
            Face::Body => BODY,
            Face::Bold => BODY_BOLD,
            Face::LatinItalic => LATIN_ITALIC,
            Face::LatinBoldItalic => LATIN_BOLD_ITALIC,
            Face::CjkEmphasis => CJK_EMPHASIS,
            Face::Mono => MONO,
            Face::MonoBold => MONO_BOLD,
            Face::MonoItalic => MONO_ITALIC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Weighting {
    pub strong: bool,
    pub emphasis: bool,
}

pub(crate) fn prose_face(weighting: Weighting, wide: bool) -> Face {
    match (weighting.strong, weighting.emphasis, wide) {
        (false, false, _) => Face::Body,
        (true, false, _) | (true, true, true) => Face::Bold,
        (false, true, true) => Face::CjkEmphasis,
        (false, true, false) => Face::LatinItalic,
        (true, true, false) => Face::LatinBoldItalic,
    }
}

pub(crate) fn code_face(weighting: Weighting, wide: bool) -> Face {
    if wide {
        return if weighting.strong {
            Face::Bold
        } else {
            Face::Body
        };
    }
    match (weighting.strong, weighting.emphasis) {
        (true, _) => Face::MonoBold,
        (false, true) => Face::MonoItalic,
        (false, false) => Face::Mono,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spacing {
    FollowNeighbor,
    Narrow,
}

pub(crate) fn segments(
    text: &str,
    spacing: Spacing,
) -> impl Iterator<Item = (Range<usize>, bool)> + '_ {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        let (start, first) = chars.next()?;
        let wide = is_wide(first);
        let mut end = start + first.len_utf8();
        while let Some(&(index, ch)) = chars.peek() {
            let neutral = spacing == Spacing::FollowNeighbor && is_neutral(ch);
            if is_wide(ch) != wide && !neutral {
                break;
            }
            end = index + ch.len_utf8();
            let _ = chars.next();
        }
        Some((start..end, wide))
    })
}

fn is_neutral(ch: char) -> bool {
    ch == ' ' || ch == '\n'
}

pub(crate) fn is_wide(ch: char) -> bool {
    matches!(
        u32::from(ch),
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x20000..=0x3FFFD
    )
}
