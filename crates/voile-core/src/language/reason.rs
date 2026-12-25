use std::fmt;
use std::io;
use std::sync::Arc;

use thiserror::Error;

use super::{Language, Localized, localized};

/// 報表裡保留的錯誤或原因：可以複製與比較，顯示時才決定語言。`Display` 是繁體中文。
#[derive(Clone)]
pub struct Reason(Arc<dyn Localized + Send + Sync>);

impl Reason {
    /// 保留一個錯誤。
    pub fn new(error: impl Localized + Send + Sync + 'static) -> Self {
        Self(Arc::new(error))
    }
}

impl Localized for Reason {
    fn localized(&self, language: Language) -> String {
        self.0.localized(language)
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl fmt::Debug for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}", self.to_string())
    }
}

impl PartialEq for Reason {
    fn eq(&self, other: &Self) -> bool {
        self.to_string() == other.to_string()
    }
}

impl Eq for Reason {}

/// 放在 [`io::Error`] 裡、由本程式產生的路徑問題。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum PathFault {
    #[error("不是資料夾")]
    NotAFolder,
    #[error("路徑沒有檔名")]
    NoFileName,
}

localized! {
    PathFault {
        NotAFolder => { en: "It isn't a folder", ja: "フォルダーではありません" },
        NoFileName => { en: "The path has no file name", ja: "パスにファイル名がありません" },
    }
}

impl From<PathFault> for io::Error {
    fn from(fault: PathFault) -> Self {
        let kind = match fault {
            PathFault::NotAFolder => io::ErrorKind::NotADirectory,
            PathFault::NoFileName => io::ErrorKind::InvalidInput,
        };
        Self::new(kind, fault)
    }
}

/// 作業系統的說明維持原樣，只有本程式產生的 [`PathFault`] 會換語言。
impl Localized for io::Error {
    fn localized(&self, language: Language) -> String {
        self.get_ref()
            .and_then(|inner| inner.downcast_ref::<PathFault>())
            .map_or_else(|| self.to_string(), |fault| fault.localized(language))
    }
}
