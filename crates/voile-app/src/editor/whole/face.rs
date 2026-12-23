use std::ops::Range;
use std::vec::IntoIter;

use iced::Theme;
use iced::advanced::text::Highlighter;
use iced::advanced::text::highlighter::Format;

use crate::render::{self, Spacing};

pub(super) struct WideRuns {
    line: usize,
}

impl Highlighter for WideRuns {
    type Settings = ();
    type Highlight = ();
    type Iterator<'a> = IntoIter<(Range<usize>, ())>;

    fn new(_settings: &Self::Settings) -> Self {
        Self { line: 0 }
    }

    fn update(&mut self, _settings: &Self::Settings) {}

    fn change_line(&mut self, line: usize) {
        self.line = self.line.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.line += 1;
        if line.is_ascii() {
            return Vec::new().into_iter();
        }
        render::segments(line, Spacing::Narrow)
            .filter_map(|(range, wide)| wide.then_some((range, ())))
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "highlight_with 規定的函式型別"
)]
pub(super) fn format((): &(), _theme: &Theme) -> Format<iced::Font> {
    Format {
        color: None,
        font: Some(render::DEFAULT_FONT),
    }
}
