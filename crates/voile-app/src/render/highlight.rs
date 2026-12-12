use std::ops::Range;

use iced::Color;
use iced::font::{Style, Weight};
use iced::highlighter::{Settings, Stream, Theme};

use super::font::{self, Face, Spacing, Weighting};
use super::model::{Code, CodeRun, Highlight};

pub(crate) fn code(language: Option<String>, text: String, dark: bool) -> Code {
    let runs = runs(&text, language.as_deref(), dark);
    Code {
        language,
        text,
        runs,
    }
}

pub(crate) fn raw(text: String) -> Code {
    let runs = runs(&text, None, false);
    Code {
        language: None,
        text,
        runs,
    }
}

pub(crate) fn rehighlight(code: &mut Code, dark: bool) {
    if code.language.is_some() {
        code.runs = runs(&code.text, code.language.as_deref(), dark);
    }
}

pub(crate) fn normalize_code_text(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    match text.strip_suffix('\n') {
        Some(trimmed) => trimmed.to_owned(),
        None => text,
    }
}

fn runs(text: &str, language: Option<&str>, dark: bool) -> Vec<CodeRun> {
    let mut stream = language.and_then(token).map(|token| {
        Stream::new(&Settings {
            theme: if dark {
                Theme::Base16Ocean
            } else {
                Theme::InspiredGitHub
            },
            token: token.to_owned(),
        })
    });
    let mut runs = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        match stream.as_mut() {
            Some(stream) => {
                for (range, highlight) in stream.highlight_line(body) {
                    let weighting =
                        highlight
                            .font()
                            .map_or_else(Weighting::default, |font| Weighting {
                                strong: font.weight == Weight::Bold,
                                emphasis: font.style == Style::Italic,
                            });
                    let range = offset + range.start..offset + range.end;
                    push_segments(&mut runs, text, range, weighting, highlight.color());
                }
                stream.commit();
            }
            None => push_segments(
                &mut runs,
                text,
                offset..offset + body.len(),
                Weighting::default(),
                None,
            ),
        }
        if body.len() < line.len() {
            let newline = offset + body.len()..offset + line.len();
            push_run(&mut runs, newline, Face::Mono, None);
        }
        offset += line.len();
    }
    runs
}

fn token(language: &str) -> Option<&str> {
    language
        .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '{'))
        .next()
        .filter(|token| !token.is_empty())
}

fn push_segments(
    runs: &mut Vec<CodeRun>,
    text: &str,
    range: Range<usize>,
    weighting: Weighting,
    color: Option<Color>,
) {
    for (segment, wide) in font::segments(&text[range.clone()], Spacing::Narrow) {
        let segment = range.start + segment.start..range.start + segment.end;
        push_run(runs, segment, font::code_face(weighting, wide), color);
    }
}

fn push_run(runs: &mut Vec<CodeRun>, range: Range<usize>, face: Face, color: Option<Color>) {
    if let Some(last) = runs.last_mut()
        && last.range.end == range.start
        && last.face == face
        && last.color == color
    {
        last.range.end = range.end;
        return;
    }
    runs.push(CodeRun {
        range,
        face,
        color,
        highlight: Highlight::None,
    });
}
