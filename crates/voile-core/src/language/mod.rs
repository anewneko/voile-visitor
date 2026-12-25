//! 介面語言：支援的語言、使用者的選擇，以及能換語言的錯誤訊息（[`Localized`]）。
//!
//! 錯誤型別的 `Display` 一律是繁體中文，給 MCP 與記錄使用；GUI 用 [`Localized::localized`]
//! 取得介面語言的文字。

mod reason;

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

pub(crate) use reason::PathFault;
pub use reason::Reason;

const SYSTEM: &str = "system";

/// 介面支援的語言。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// 繁體中文。
    TraditionalChinese,
    /// 英文。
    English,
    /// 日文。
    Japanese,
}

impl Language {
    /// 所有支援的語言，依設定裡顯示的順序。
    pub const ALL: [Self; 3] = [Self::TraditionalChinese, Self::English, Self::Japanese];

    /// 系統語言不在支援的語言裡時使用的語言。
    pub const FALLBACK: Self = Self::English;

    /// 語言代碼（BCP 47），也是寫進偏好設定的值。
    pub fn code(self) -> &'static str {
        match self {
            Self::TraditionalChinese => "zh-TW",
            Self::English => "en",
            Self::Japanese => "ja",
        }
    }

    /// 語言代碼對應的語言；沒有支援時為 `None`。
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code().eq_ignore_ascii_case(code))
    }

    /// 系統語言（例如 `zh-CN`、`en-US`）要用的介面語言。只比對主要語言，不分地區與字體，所以
    /// 所有中文系統都是繁體中文；沒有支援的語言或讀不到系統語言時是 [`Self::FALLBACK`]。
    pub fn for_system(locale: Option<&str>) -> Self {
        let wanted = locale.map_or_default(primary);
        Self::ALL
            .into_iter()
            .find(|language| primary(language.code()).eq_ignore_ascii_case(wanted))
            .unwrap_or(Self::FALLBACK)
    }
}

fn primary(locale: &str) -> &str {
    locale.split(['-', '_', '.']).next().unwrap_or_default()
}

/// 使用者選擇的介面語言。
///
/// 偏好設定裡是 `"system"` 或語言代碼；認不得的代碼（例如較新版本才有的語言）視為跟隨系統。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "&'static str")]
pub enum LanguageChoice {
    /// 跟隨系統語言（預設）。
    #[default]
    System,
    /// 固定使用一種語言。
    Fixed(Language),
}

impl LanguageChoice {
    /// 實際使用的語言；`locale` 是系統語言，讀不到時為 `None`。
    pub fn resolve(self, locale: Option<&str>) -> Language {
        match self {
            Self::System => Language::for_system(locale),
            Self::Fixed(language) => language,
        }
    }
}

impl From<String> for LanguageChoice {
    fn from(code: String) -> Self {
        Language::from_code(&code).map_or(Self::System, Self::Fixed)
    }
}

impl From<LanguageChoice> for &'static str {
    fn from(choice: LanguageChoice) -> Self {
        match choice {
            LanguageChoice::System => SYSTEM,
            LanguageChoice::Fixed(language) => language.code(),
        }
    }
}

/// 能以介面語言顯示的錯誤或原因。`Display` 固定是繁體中文。
///
/// 會顯示在 GUI 的錯誤都要實作；只有 MCP 會用到的（`amend`）不實作。
pub trait Localized: fmt::Display {
    /// 以 `language` 顯示的文字。
    ///
    /// 英文與日文還沒有翻譯，先顯示中文；翻譯時改成沒有預設實作的方法，編譯器會列出所有缺漏。
    fn localized(&self, language: Language) -> String {
        match language {
            Language::TraditionalChinese | Language::English | Language::Japanese => {
                self.to_string()
            }
        }
    }
}
