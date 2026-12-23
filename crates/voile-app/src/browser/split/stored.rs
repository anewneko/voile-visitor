use voile_core::session::SplitState;

use super::{Half, Split};
use crate::browser::Browser;
use crate::browser::tab::TabId;

const SCALE: f32 = 1000.0;

impl Split {
    pub(in crate::browser) fn restored(
        state: SplitState,
        active: usize,
        id: impl Fn(usize) -> TabId,
    ) -> Self {
        let (other, focus) = if active == state.left {
            (state.right, Half::Left)
        } else {
            (state.left, Half::Right)
        };
        Self {
            other: id(other),
            focus,
            ratio: f32::from(state.ratio) / SCALE,
        }
    }
}

impl Browser {
    pub(in crate::browser) fn split_state(&self) -> Option<SplitState> {
        let [left, right] = self.split_tabs()?.map(|id| self.tab_index(id));
        Some(SplitState {
            left: left?,
            right: right?,
            ratio: permille(self.split?.ratio),
        })
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "先夾在 0～1000 之間"
)]
fn permille(ratio: f32) -> u16 {
    (ratio * SCALE).round().clamp(0.0, SCALE) as u16
}
