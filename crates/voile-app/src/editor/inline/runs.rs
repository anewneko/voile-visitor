use iced::advanced::text::Span;

use super::display::{Display, Part};
use super::markup::{Kind, Style};
use crate::render::{
    Colors, Face, HEADING_LINE_HEIGHT, Highlight, LINE_HEIGHT, Mark, Run, Spacing, TEXT_SIZE,
    Weighting, Zoom, code_face, heading_size, prose_accent, prose_face, private_ends, segments,
    text_span,
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Look {
    pub colors: Colors,
    pub zoom: Zoom,
    pub heading: Option<u8>,
    pub broken: Vec<bool>,
}

impl Look {
    pub(crate) fn size(&self) -> f32 {
        self.zoom
            .scale(self.heading.map_or(TEXT_SIZE, heading_size))
    }

    pub(crate) fn line_height(&self) -> f32 {
        if self.heading.is_some() {
            HEADING_LINE_HEIGHT
        } else {
            LINE_HEIGHT
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub run: Run,
    pub composing: bool,
}

pub(crate) fn pieces(display: &Display, heading: bool) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for chunk in &display.chunks {
        if chunk.display.is_empty() {
            continue;
        }
        let text = &display.text[chunk.display.clone()];
        let style = chunk.style;
        let weighting = Weighting {
            strong: style.strong,
            emphasis: style.emphasis,
            heading,
        };
        let composing = chunk.part == Part::Preedit;
        let mut push = |run: Run| pieces.push(Piece { run, composing });
        match (chunk.part, style.kind) {
            (Part::Marker, _) => prose(text, weighting, Mark::Faded, Style::default(), &mut push),
            (Part::Preedit, _) => prose(text, weighting, Mark::Plain, Style::default(), &mut push),
            (_, Kind::Code) => code(text, weighting, style, &mut push),
            (_, Kind::Footnote) => {
                prose(text, weighting, Mark::FootnoteReference, style, &mut push);
            }
            (_, Kind::Faded) => prose(text, weighting, Mark::Faded, style, &mut push),
            (_, Kind::Text) => prose(text, weighting, Mark::Plain, style, &mut push),
        }
    }
    pieces
}

pub(crate) fn spans(pieces: &[Piece], look: &Look) -> Vec<Span<'static, usize>> {
    pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| {
            let ends = private_ends(pieces, index, |piece| piece.run.private);
            let broken = piece
                .run
                .link
                .is_some_and(|link| look.broken.get(link) == Some(&true));
            text_span(&piece.run, &look.colors, look.zoom, broken, ends)
                .underline(piece.composing)
                .to_static()
        })
        .collect()
}

fn prose(text: &str, weighting: Weighting, mark: Mark, style: Style, push: &mut impl FnMut(Run)) {
    for (range, wide) in segments(text, Spacing::FollowNeighbor) {
        push(Run {
            accent: prose_accent(weighting, wide),
            ..run(&text[range], prose_face(weighting, wide), mark, style)
        });
    }
}

fn code(text: &str, weighting: Weighting, style: Style, push: &mut impl FnMut(Run)) {
    let parts: Vec<_> = segments(text, Spacing::Narrow).collect();
    let count = parts.len();
    for (index, (range, wide)) in parts.into_iter().enumerate() {
        let mark = Mark::Code {
            first: index == 0,
            last: index + 1 == count,
        };
        push(run(&text[range], code_face(weighting, wide), mark, style));
    }
}

fn run(text: &str, face: Face, mark: Mark, style: Style) -> Run {
    Run {
        text: text.to_owned(),
        face,
        accent: false,
        mark,
        link: style.link,
        strikethrough: style.strikethrough,
        highlight: Highlight::None,
        private: false,
        source: 0..0,
    }
}
