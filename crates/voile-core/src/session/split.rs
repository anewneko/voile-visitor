use serde::{Deserialize, Serialize};

const EVEN: u16 = 500;
const LEAST: u16 = 50;

/// 左右對照的狀態。有焦點的那一邊由 [`Session::active`](super::Session::active) 得知。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitState {
    /// 左邊的分頁在 [`Session::tabs`](super::Session::tabs) 中的位置。
    pub left: usize,
    /// 右邊的分頁在 [`Session::tabs`](super::Session::tabs) 中的位置。
    pub right: usize,
    /// 左邊佔的寬度（千分比）；沒有這個欄位時左右各半。
    #[serde(default = "even")]
    pub ratio: u16,
}

fn even() -> u16 {
    EVEN
}

impl SplitState {
    pub(super) fn checked(self, tabs: usize, active: usize) -> Option<Self> {
        let valid = self.left != self.right
            && self.left < tabs
            && self.right < tabs
            && (active == self.left || active == self.right);
        valid.then_some(Self {
            ratio: self.ratio.clamp(LEAST, 1000 - LEAST),
            ..self
        })
    }
}
