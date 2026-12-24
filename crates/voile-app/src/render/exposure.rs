use std::ops::Range;

use voile_core::document::SourceRange;
use voile_core::privacy;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Exposure(Vec<SourceRange>);

impl Exposure {
    pub(crate) fn of(source: &str) -> Self {
        Self(privacy::exposed_spans(source))
    }

    pub(crate) fn covers(&self, range: &Range<usize>) -> bool {
        !range.is_empty()
            && self
                .0
                .iter()
                .any(|exposed| exposed.start <= range.start && range.end <= exposed.end)
    }

    pub(crate) fn split(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let mut parts = Vec::new();
        let mut start = range.start;
        let edges = self
            .0
            .iter()
            .flat_map(|exposed| [exposed.start, exposed.end]);
        for edge in edges.filter(|edge| range.contains(edge)) {
            if start < edge {
                parts.push(start..edge);
                start = edge;
            }
        }
        if start < range.end {
            parts.push(start..range.end);
        }
        parts
    }
}
