use voile_core::document::{Block, BlockId, Document, SourceRange};

use super::history::{Change, Kind};
use super::{State, Step};

impl State {
    pub(super) fn toggle_task(
        &mut self,
        document: &mut Document,
        block: BlockId,
        at: usize,
    ) -> Step {
        let Some(offset) = document
            .block(block)
            .map(|block: &Block| block.range().start + at)
        else {
            return Step::default();
        };
        let Some(replacement) = toggled(document.source(), offset) else {
            return Step::default();
        };
        let removed = document.source()[offset..=offset].to_owned();
        self.session = None;
        self.history.seal();
        document
            .replace_range(SourceRange::new(offset, offset + 1), replacement)
            .expect("核取框的字元是 ASCII，前後必在字元邊界");
        self.history.record(Change {
            at: offset,
            removed,
            inserted: replacement.to_owned(),
            cursor_before: offset,
            cursor_after: offset,
            kind: Kind::Other,
        });
        Step::changed()
    }
}

fn toggled(source: &str, offset: usize) -> Option<&'static str> {
    let open = offset.checked_sub(1)?;
    if source.get(open..offset)? != "[" || source.get(offset + 1..offset + 2)? != "]" {
        return None;
    }
    match source.get(offset..=offset)? {
        " " => Some("x"),
        "x" | "X" => Some(" "),
        _ => None,
    }
}
