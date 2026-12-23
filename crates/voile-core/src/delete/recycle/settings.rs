#![expect(unsafe_code, reason = "讀取資源回收筒的設定要呼叫 Win32 API")]

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows_core::{HSTRING, PCWSTR};

use super::RecycleError;
use crate::delete::contents::size_of;

const VOLUMES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume";
const POLICIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
const LONGEST: usize = 1024;
const MEGABYTE: u64 = 1024 * 1024;

#[derive(Debug, Default, Clone, Copy)]
struct Settings {
    disabled: bool,
    megabytes: Option<u32>,
}

impl Settings {
    fn allow(self, size: impl FnOnce() -> u64) -> Result<(), RecycleError> {
        if self.disabled {
            return Err(RecycleError::Disabled);
        }
        match self.megabytes {
            Some(limit) if size() > u64::from(limit) * MEGABYTE => Err(RecycleError::TooBig),
            _ => Ok(()),
        }
    }
}

pub(super) fn check(path: &Path) -> Result<(), RecycleError> {
    read(path).allow(|| size_of(path))
}

fn read(path: &Path) -> Settings {
    let set = |root, key: &str, name| dword(root, key, name).is_some_and(|value| value != 0);
    let forbidden = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .any(|root| set(root, POLICIES, "NoRecycleFiles"));
    let Some(volume) = volume_of(path) else {
        return Settings {
            disabled: forbidden,
            megabytes: None,
        };
    };
    let key = format!(r"{VOLUMES}\{volume}");
    Settings {
        disabled: forbidden || set(HKEY_CURRENT_USER, &key, "NukeOnDelete"),
        megabytes: dword(HKEY_CURRENT_USER, &key, "MaxCapacity"),
    }
}

fn volume_of(path: &Path) -> Option<String> {
    let mut mount = [0u16; LONGEST];
    let mut volume = [0u16; LONGEST];
    // SAFETY: 兩個緩衝區都在呼叫期間有效，長度由切片帶入，結果以 0 結尾。
    unsafe {
        GetVolumePathNameW(&HSTRING::from(path.as_os_str()), &mut mount).ok()?;
        GetVolumeNameForVolumeMountPointW(PCWSTR(mount.as_ptr()), &mut volume).ok()?;
    }
    let name = String::from_utf16_lossy(&volume);
    let start = name.find('{')?;
    let end = name.find('}')?;
    name.get(start..=end).map(str::to_owned)
}

fn dword(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: value 是 4 個位元組的 u32，size 也是 4，RRF_RT_REG_DWORD 保證不會寫入更多。
    let result = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast::<c_void>()),
            Some(&raw mut size),
        )
    };
    result.is_ok().then_some(value)
}

#[cfg(test)]
mod tests {
    use super::{MEGABYTE, Settings};
    use crate::delete::RecycleError;

    #[test]
    fn a_bin_that_is_off_or_too_small_refuses_before_anything_is_deleted() {
        let off = Settings {
            disabled: true,
            megabytes: None,
        };
        assert_eq!(off.allow(|| 0), Err(RecycleError::Disabled));
        let small = Settings {
            disabled: false,
            megabytes: Some(1),
        };
        assert_eq!(small.allow(|| MEGABYTE), Ok(()));
        assert_eq!(small.allow(|| MEGABYTE + 1), Err(RecycleError::TooBig));
        assert_eq!(Settings::default().allow(|| u64::MAX), Ok(()));
    }
}
