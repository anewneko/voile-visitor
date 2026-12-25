mod bundle;

use std::ops::Range;

use iced::Font;
use iced::font::{Family, Style, Weight};
use voile_core::language::Language;

use crate::i18n::language;

#[cfg(test)]
pub(crate) use bundle::bundled;
use bundle::{JAPANESE_FALLBACK, MONO_FALLBACK, SANS_FALLBACK};
pub(crate) use bundle::{follow_language, load};

pub(crate) const BODY: Font = Font::with_name(bundle::SANS);
const BODY_BOLD: Font = Font {
    weight: Weight::Bold,
    ..BODY
};
const HEADING: Font = Font {
    weight: Weight::Bold,
    ..Font::with_name(bundle::SERIF)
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
pub(crate) const MONO: Font = Font::with_name(bundle::MONO);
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
    Heading,
    LatinItalic,
    LatinBoldItalic,
    Mono,
    MonoBold,
    MonoItalic,
}

impl Face {
    pub(crate) fn font(self) -> Font {
        self.font_for(bundle::uses_fallback())
    }

    pub(crate) fn font_for(self, fallback: bool) -> Font {
        let font = match self {
            Face::Body => BODY,
            Face::Bold => BODY_BOLD,
            Face::Heading => HEADING,
            Face::LatinItalic => LATIN_ITALIC,
            Face::LatinBoldItalic => LATIN_BOLD_ITALIC,
            Face::Mono => MONO,
            Face::MonoBold => MONO_BOLD,
            Face::MonoItalic => MONO_ITALIC,
        };
        if fallback { replace_family(font) } else { font }
    }
}

pub(crate) fn document() -> Font {
    Face::Body.font()
}

pub(crate) fn ui() -> Font {
    interface(Face::Body)
}

pub(crate) fn ui_bold() -> Font {
    interface(Face::Bold)
}

pub(crate) fn heading() -> Font {
    interface(Face::Heading)
}

fn interface(face: Face) -> Font {
    interface_font(face, language(), bundle::uses_fallback())
}

fn interface_font(face: Face, language: Language, fallback: bool) -> Font {
    let font = face.font_for(fallback);
    if language != Language::Japanese {
        return font;
    }
    let family = match font.family {
        Family::Name(bundle::SANS) => Family::Name(bundle::JAPANESE_SANS),
        Family::Name(bundle::SERIF) => Family::Name(bundle::JAPANESE_SERIF),
        Family::Name(SANS_FALLBACK) => Family::Name(JAPANESE_FALLBACK),
        other => other,
    };
    Font { family, ..font }
}

fn body_family(language: Language, fallback: bool) -> &'static str {
    match interface_font(Face::Body, language, fallback).family {
        Family::Name(name) => name,
        _ => bundle::SANS,
    }
}

pub(crate) fn mono() -> Font {
    Face::Mono.font()
}

fn replace_family(font: Font) -> Font {
    let family = match font.family {
        Family::Name(bundle::SANS | bundle::SERIF) => Family::Name(SANS_FALLBACK),
        Family::Name(bundle::MONO) => Family::Name(MONO_FALLBACK),
        other => other,
    };
    Font { family, ..font }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Weighting {
    pub strong: bool,
    pub emphasis: bool,
    pub heading: bool,
}

pub(crate) fn prose_face(weighting: Weighting, wide: bool) -> Face {
    let latin_italic = weighting.emphasis && !wide;
    if weighting.heading && !latin_italic {
        return Face::Heading;
    }
    match (weighting.strong, weighting.emphasis, wide) {
        (false, true, false) => Face::LatinItalic,
        (true, true, false) => Face::LatinBoldItalic,
        (true, _, _) => Face::Bold,
        (false, _, _) => Face::Body,
    }
}

pub(crate) fn prose_accent(weighting: Weighting, wide: bool) -> bool {
    weighting.emphasis && wide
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
