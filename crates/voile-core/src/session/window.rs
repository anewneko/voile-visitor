use serde::{Deserialize, Serialize};

use super::place::finite_or_zero;

const MINIMIZED_POSITION: f32 = -30000.0;
const MIN_SIZE: f32 = 100.0;

/// 視窗大小與位置（邏輯像素）。最大化時記錄的是還原後的大小與位置。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    /// 寬度。
    pub width: f32,
    /// 高度。
    pub height: f32,
    /// 左上角的位置；未知時為 `None`（由系統決定）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<(f32, f32)>,
    /// 是否最大化。
    #[serde(default)]
    pub maximized: bool,
}

impl WindowState {
    /// 太小、位置不合理的值改用預設，避免視窗開在看不到的地方或小到無法操作。
    #[must_use]
    pub fn sanitized(self, default_size: (f32, f32)) -> Self {
        let size_ok = |value: f32| value.is_finite() && value >= MIN_SIZE;
        let (width, height) = if size_ok(self.width) && size_ok(self.height) {
            (self.width, self.height)
        } else {
            default_size
        };
        let position = self
            .position
            .filter(|&(x, y)| plausible_position(x) && plausible_position(y));
        Self {
            width,
            height,
            position,
            maximized: self.maximized,
        }
    }
}

fn plausible_position(value: f32) -> bool {
    value.is_finite() && value > MINIMIZED_POSITION && value < -MINIMIZED_POSITION
}

/// 依視窗事件追蹤要記錄的視窗狀態。
///
/// 縮到最小時系統回報的大小（0）與位置（約 -32000）不記錄；最大化時保留最大化之前的大小與位置。
/// 大小或位置改變後，要再以 [`WindowTracker::settle`] 告知是否最大化，才會記錄下來。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowTracker {
    state: Option<WindowState>,
    size: Option<(f32, f32)>,
    position: Option<(f32, f32)>,
}

impl WindowTracker {
    /// 以上次的狀態開始（沒有時為 `None`）。
    pub fn new(state: Option<WindowState>) -> Self {
        Self {
            state,
            size: state.map(|state| (state.width, state.height)),
            position: state.and_then(|state| state.position),
        }
    }

    /// 視窗大小改變。
    pub fn resized(&mut self, width: f32, height: f32) {
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            self.size = Some((width, height));
        }
    }

    /// 視窗移動。
    pub fn moved(&mut self, x: f32, y: f32) {
        if plausible_position(x) && plausible_position(y) {
            self.position = Some((x, y));
        }
    }

    /// 得知視窗目前是否最大化：沒有最大化時，記錄最新的大小與位置。
    pub fn settle(&mut self, maximized: bool) {
        match (&mut self.state, maximized) {
            (Some(state), true) => state.maximized = true,
            (None, true) => self.state = self.latest(true, None),
            (_, false) => self.state = self.latest(false, self.position),
        }
    }

    fn latest(&self, maximized: bool, position: Option<(f32, f32)>) -> Option<WindowState> {
        let (width, height) = self.size?;
        Some(WindowState {
            width: finite_or_zero(width),
            height: finite_or_zero(height),
            position,
            maximized,
        })
    }

    /// 要記錄的視窗狀態。
    pub fn state(&self) -> Option<WindowState> {
        self.state
    }
}
