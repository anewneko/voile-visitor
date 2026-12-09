use iced::{Task, window};

use super::Message;

const TITLE_BAR_HEIGHT: i32 = 32;
const GRIP_MARGIN: i32 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Frame {
    fn width(self) -> i32 {
        self.right - self.left
    }

    fn height(self) -> i32 {
        self.bottom - self.top
    }

    fn shifted(self, dx: i32, dy: i32) -> Self {
        Self {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
    }

    fn title_bar(self) -> Self {
        let margin = GRIP_MARGIN.min(self.width() / 4).max(0);
        Self {
            left: self.left + margin,
            top: self.top,
            right: (self.right - margin).max(self.left + margin + 1),
            bottom: self.top + TITLE_BAR_HEIGHT,
        }
    }

    fn centered_in(self, area: Self) -> Self {
        let width = self.width().clamp(1, area.width().max(1));
        let height = self.height().clamp(1, area.height().max(1));
        let left = area.left + (area.width() - width) / 2;
        let top = area.top + (area.height() - height) / 2;
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}

pub(super) fn keep_on_screen() -> Task<Message> {
    window::latest()
        .then(|id| match id {
            Some(id) => window::run(id, |window| platform::rescue(window)),
            None => Task::none(),
        })
        .discard()
}

#[cfg(windows)]
mod platform {
    #![expect(unsafe_code, reason = "查詢螢幕範圍、把視窗移回螢幕內要呼叫 Win32 API")]

    use iced::window::Window;
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
        MonitorFromPoint, MonitorFromRect,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, SetWindowPlacement, WINDOWPLACEMENT,
    };

    use super::Frame;

    pub(super) fn rescue(window: &dyn Window) {
        let Ok(handle) = window.window_handle() else {
            return;
        };
        if let RawWindowHandle::Win32(handle) = handle.as_raw() {
            rescue_hwnd(handle.hwnd.get() as HWND);
        }
    }

    fn rescue_hwnd(hwnd: HWND) {
        let Some(work) = primary_work_area() else {
            return;
        };
        let mut placement = WINDOWPLACEMENT {
            length: u32::try_from(size_of::<WINDOWPLACEMENT>()).unwrap_or(u32::MAX),
            ..WINDOWPLACEMENT::default()
        };
        // SAFETY: hwnd 來自 iced 目前開著的視窗；placement 是本函式內的有效結構，length 已設定。
        if unsafe { GetWindowPlacement(hwnd, &raw mut placement) } == 0 {
            return;
        }
        let normal = from_rect(placement.rcNormalPosition);
        let on_screen = normal.shifted(work.left, work.top);
        if is_on_some_monitor(on_screen.title_bar()) {
            return;
        }
        let workspace = work.shifted(-work.left, -work.top);
        placement.rcNormalPosition = to_rect(normal.centered_in(workspace));
        // SAFETY: 同上；只改了 rcNormalPosition，其餘欄位是 GetWindowPlacement 取得的值。
        unsafe {
            SetWindowPlacement(hwnd, &raw const placement);
        }
    }

    fn primary_work_area() -> Option<Frame> {
        // SAFETY: MonitorFromPoint 只讀取傳入的值；DEFAULTTOPRIMARY 保證回傳有效的螢幕。
        let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(u32::MAX),
            ..MONITORINFO::default()
        };
        // SAFETY: monitor 是上面取得的螢幕；info 是本函式內的有效結構，cbSize 已設定。
        let found = unsafe { GetMonitorInfoW(monitor, &raw mut info) } != 0;
        found.then(|| from_rect(info.rcWork))
    }

    fn is_on_some_monitor(frame: Frame) -> bool {
        let rect = to_rect(frame);
        // SAFETY: rect 是本函式內的有效結構，MonitorFromRect 只讀取它。
        let monitor = unsafe { MonitorFromRect(&raw const rect, MONITOR_DEFAULTTONULL) };
        !monitor.is_null()
    }

    fn from_rect(rect: RECT) -> Frame {
        Frame {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    fn to_rect(frame: Frame) -> RECT {
        RECT {
            left: frame.left,
            top: frame.top,
            right: frame.right,
            bottom: frame.bottom,
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub(super) fn rescue(_window: &dyn iced::window::Window) {}
}

#[cfg(test)]
mod tests {
    use super::Frame;

    fn frame(left: i32, top: i32, right: i32, bottom: i32) -> Frame {
        Frame {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn the_title_bar_is_the_draggable_strip_at_the_top() {
        assert_eq!(
            frame(100, 200, 1100, 900).title_bar(),
            frame(148, 200, 1052, 232)
        );
        let narrow = frame(0, 0, 40, 300).title_bar();
        assert!(narrow.right > narrow.left);
        assert_eq!(narrow.bottom, 32);
    }

    #[test]
    fn rescued_windows_keep_their_size_centered_in_the_work_area() {
        let work = frame(0, 0, 2880, 1860);
        assert_eq!(
            frame(6000, 450, 7372, 1556).centered_in(work),
            frame(754, 377, 2126, 1483)
        );
    }

    #[test]
    fn windows_larger_than_the_work_area_are_shrunk_to_fit() {
        let work = frame(0, 0, 1280, 720);
        assert_eq!(frame(-4000, -3000, 0, 0).centered_in(work), work);
    }
}
