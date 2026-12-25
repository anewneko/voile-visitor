use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::Preferences;
use crate::draft::{config_dir, write_atomically};
use crate::language::localized;

const FORMAT_VERSION: u32 = 1;
const FILE_NAME: &str = "preferences.json";
const SET_ASIDE_EXTENSION: &str = "bad";

/// 偏好設定的存放處：一個 JSON 檔（預設是設定目錄下的 `preferences.json`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreferenceStore {
    file: PathBuf,
}

/// 讀寫偏好設定的錯誤。
#[derive(Debug, Error)]
pub enum PreferenceError {
    /// 讀寫檔案失敗。
    #[error("無法存取 {}：{source}", path.display())]
    Io {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 內容損毀或格式不符。
    #[error("{} 已損毀：{source}", path.display())]
    Corrupt {
        /// 檔案路徑。
        path: PathBuf,
        /// 解析錯誤。
        source: serde_json::Error,
    },
    /// 由較新版本的程式寫入，無法讀取。
    #[error("{} 的格式版本 {version} 無法讀取", path.display())]
    UnknownVersion {
        /// 檔案路徑。
        path: PathBuf,
        /// 檔案中的版本號。
        version: u32,
    },
}

localized! {
    PreferenceError {
        Io { path, source } => {
            en: "Couldn't access {path}: {source}",
            ja: "{path} にアクセスできませんでした：{source}",
        },
        Corrupt { path, source } => {
            en: "{path} is corrupted: {source}",
            ja: "{path} が破損しています：{source}",
        },
        UnknownVersion { path, version } => {
            en: "{path} uses format version {version}, which can't be read",
            ja: "{path} の形式バージョン {version} は読み取れません",
        },
    }
}

#[derive(Serialize)]
struct PreferencesRef<'a> {
    version: u32,
    #[serde(flatten)]
    preferences: &'a Preferences,
}

#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

impl PreferenceStore {
    /// 使用指定的檔案；所在資料夾在第一次寫入時才建立。
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    /// 設定目錄（見 [`config_dir`]）下的 `preferences.json`。找不到設定目錄時為 `None`。
    pub fn in_config_dir() -> Option<Self> {
        config_dir().map(|dir| Self::new(dir.join(FILE_NAME)))
    }

    /// 檔案路徑。
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// 讀取偏好設定；檔案不存在時是預設值。信任網域清單會整理過（見 [`Preferences::tidy`]）。
    pub fn load(&self) -> Result<Preferences, PreferenceError> {
        let bytes = match fs::read(&self.file) {
            Ok(bytes) => bytes,
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(Preferences::default());
            }
            Err(source) => return Err(self.io_error(source)),
        };
        let corrupt = |source| PreferenceError::Corrupt {
            path: self.file.clone(),
            source,
        };
        let VersionOnly { version } = serde_json::from_slice(&bytes).map_err(corrupt)?;
        if version != FORMAT_VERSION {
            return Err(PreferenceError::UnknownVersion {
                path: self.file.clone(),
                version,
            });
        }
        let mut preferences: Preferences = serde_json::from_slice(&bytes).map_err(corrupt)?;
        preferences.tidy();
        Ok(preferences)
    }

    /// 寫入偏好設定（寫暫存檔再改名）。
    pub fn save(&self, preferences: &Preferences) -> Result<(), PreferenceError> {
        let bytes = serde_json::to_vec_pretty(&PreferencesRef {
            version: FORMAT_VERSION,
            preferences,
        })
        .expect("偏好設定只含字串與列舉，序列化不會失敗");
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir).map_err(|source| self.io_error(source))?;
        }
        write_atomically(&self.file, &bytes).map_err(|source| self.io_error(source))
    }

    /// 把無法讀取的檔案改名成「原檔名.bad」（蓋掉之前留下的），之後就可以重新寫入。
    /// 回傳改名後的路徑。
    pub fn set_aside(&self) -> Result<PathBuf, PreferenceError> {
        let mut name = self.file.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(SET_ASIDE_EXTENSION);
        let target = self.file.with_file_name(name);
        fs::rename(&self.file, &target).map_err(|source| self.io_error(source))?;
        Ok(target)
    }

    fn io_error(&self, source: io::Error) -> PreferenceError {
        PreferenceError::Io {
            path: self.file.clone(),
            source,
        }
    }
}
