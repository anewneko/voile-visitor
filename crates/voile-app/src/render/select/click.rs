use std::time::Duration;

const FALLBACK: Duration = Duration::from_millis(500);
const LONGEST: Duration = Duration::from_millis(5000);

pub(super) fn double_click_interval() -> Duration {
    sanitize(platform::double_click_millis())
}

fn sanitize(millis: u32) -> Duration {
    if millis == 0 {
        return FALLBACK;
    }
    Duration::from_millis(u64::from(millis)).min(LONGEST)
}

#[cfg(windows)]
mod platform {
    #![expect(unsafe_code, reason = "讀取系統的雙擊間隔要呼叫 Win32 API")]

    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

    pub(super) fn double_click_millis() -> u32 {
        // SAFETY: GetDoubleClickTime 沒有參數、不會失敗，只回傳目前的雙擊間隔毫秒數。
        unsafe { GetDoubleClickTime() }
    }
}

#[cfg(not(windows))]
mod platform {
    pub(super) fn double_click_millis() -> u32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_odd_intervals_fall_back_to_sane_values() {
        assert_eq!(sanitize(0), FALLBACK);
        assert_eq!(sanitize(320), Duration::from_millis(320));
        assert_eq!(sanitize(60_000), LONGEST);
    }

    #[test]
    fn the_system_interval_is_usable() {
        let interval = double_click_interval();
        assert!(interval > Duration::ZERO && interval <= LONGEST);
    }
}
