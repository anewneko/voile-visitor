//! 偏好設定：網路圖片的載入政策、永久信任的網域與介面語言，存在設定目錄（[`crate::draft::config_dir`]）
//! 下的 `preferences.json`。
//!
//! 主題與字級倍率屬於瀏覽狀態，仍在 `session.json`（見 [`crate::session::Session`]）。

mod host;
mod store;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::language::LanguageChoice;

pub use host::{HostError, host_of, normalize_host};
pub use store::{PreferenceError, PreferenceStore};

/// 網路圖片的預設載入方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteImages {
    /// 點了才載入（預設）；信任的網域除外。
    #[default]
    Ask,
    /// 一律載入。
    Always,
}

/// 使用者的偏好設定。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Preferences {
    /// 網路圖片的預設載入方式；舊檔沒有這個欄位時為點了才載入。
    #[serde(default)]
    pub remote_images: RemoteImages,
    /// 永久信任的網域（小寫、依字母排序、不重複）；網域本身與它的子網域都視為信任。
    #[serde(default)]
    pub trusted_hosts: Vec<String>,
    /// 介面語言；舊檔沒有這個欄位時跟隨系統。
    #[serde(default)]
    pub language: LanguageChoice,
}

impl Preferences {
    /// 不必點就能載入 `url` 的網路圖片：政策是一律載入，或網址的主機在信任的網域內。
    pub fn allows_image(&self, url: &str) -> bool {
        self.remote_images == RemoteImages::Always || self.trusts(url)
    }

    /// 網址的主機是否在信任的網域內（網域本身或它的子網域）。
    pub fn trusts(&self, url: &str) -> bool {
        host_of(url).is_some_and(|host| {
            self.trusted_hosts
                .iter()
                .any(|trusted| host::covers(trusted, &host))
        })
    }

    /// 加入信任的網域。`input` 可以是網域或整個網址，會先正規化（見 [`normalize_host`]）。
    /// 回傳正規化後的網域；已在清單中時清單不變。
    pub fn trust(&mut self, input: &str) -> Result<String, HostError> {
        let host = normalize_host(input)?;
        if let Err(at) = self.trusted_hosts.binary_search(&host) {
            self.trusted_hosts.insert(at, host.clone());
        }
        Ok(host)
    }

    /// 移除信任的網域；回傳是否有移除。
    pub fn distrust(&mut self, host: &str) -> bool {
        let before = self.trusted_hosts.len();
        self.trusted_hosts.retain(|trusted| trusted != host);
        self.trusted_hosts.len() != before
    }

    /// 讀檔後整理信任網域清單：正規化、去掉無效與重複的項目、依字母排序。
    pub fn tidy(&mut self) {
        let mut hosts: Vec<String> = self
            .trusted_hosts
            .iter()
            .filter_map(|host| normalize_host(host).ok())
            .collect();
        hosts.sort();
        hosts.dedup();
        self.trusted_hosts = hosts;
    }
}
