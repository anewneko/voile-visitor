use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::Session;
use crate::draft::{config_dir, write_atomically};
use crate::language::localized;

const FORMAT_VERSION: u32 = 1;
const FILE_NAME: &str = "session.json";

/// 瀏覽狀態的存放處：一個 JSON 檔。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStore {
    file: PathBuf,
}

/// 讀寫瀏覽狀態的錯誤。
#[derive(Debug, Error)]
pub enum SessionError {
    /// 讀寫檔案失敗。
    #[error("無法存取瀏覽狀態 {}：{source}", path.display())]
    Io {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 內容損毀或格式不符。
    #[error("瀏覽狀態 {} 已損毀：{source}", path.display())]
    Corrupt {
        /// 檔案路徑。
        path: PathBuf,
        /// 解析錯誤。
        source: serde_json::Error,
    },
    /// 由較新版本的程式寫入，無法讀取。
    #[error("瀏覽狀態 {} 的格式版本 {version} 無法讀取", path.display())]
    UnknownVersion {
        /// 檔案路徑。
        path: PathBuf,
        /// 檔案中的版本號。
        version: u32,
    },
}

localized! {
    SessionError {
        Io { path, source } => {
            en: "Couldn't access the session file {path}: {source}",
            ja: "閲覧状態 {path} にアクセスできませんでした：{source}",
        },
        Corrupt { path, source } => {
            en: "The session file {path} is corrupted: {source}",
            ja: "閲覧状態 {path} が破損しています：{source}",
        },
        UnknownVersion { path, version } => {
            en: "The session file {path} uses format version {version}, which can't be read",
            ja: "閲覧状態 {path} の形式バージョン {version} は読み取れません",
        },
    }
}

#[derive(Serialize)]
struct SessionFileRef<'a> {
    version: u32,
    #[serde(flatten)]
    session: &'a Session,
}

#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

impl SessionStore {
    /// 使用指定的檔案；所在資料夾在第一次寫入時才建立。
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    /// 設定目錄下的 `session.json`（見 [`config_dir`]）。找不到設定目錄時為 `None`。
    pub fn in_config_dir() -> Option<Self> {
        config_dir().map(|dir| Self::new(dir.join(FILE_NAME)))
    }

    /// 檔案路徑。
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// 讀取上次的瀏覽狀態；檔案不存在時為 `None`。
    pub fn load(&self) -> Result<Option<Session>, SessionError> {
        let bytes = match fs::read(&self.file) {
            Ok(bytes) => bytes,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(SessionError::Io {
                    path: self.file.clone(),
                    source,
                });
            }
        };
        let corrupt = |source| SessionError::Corrupt {
            path: self.file.clone(),
            source,
        };
        let VersionOnly { version } = serde_json::from_slice(&bytes).map_err(corrupt)?;
        if version != FORMAT_VERSION {
            return Err(SessionError::UnknownVersion {
                path: self.file.clone(),
                version,
            });
        }
        serde_json::from_slice(&bytes).map(Some).map_err(corrupt)
    }

    /// 序列化成要寫入檔案的內容（可用來比對狀態是否有變）。
    pub fn encode(session: &Session) -> Vec<u8> {
        serde_json::to_vec_pretty(&SessionFileRef {
            version: FORMAT_VERSION,
            session,
        })
        .expect("瀏覽狀態只含字串、數字與布林值，序列化不會失敗")
    }

    /// 寫入 [`SessionStore::encode`] 的結果（寫暫存檔再改名）。
    pub fn write(&self, bytes: &[u8]) -> Result<(), SessionError> {
        let io_error = |source| SessionError::Io {
            path: self.file.clone(),
            source,
        };
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir).map_err(io_error)?;
        }
        write_atomically(&self.file, bytes).map_err(io_error)
    }

    /// 寫入瀏覽狀態。
    pub fn save(&self, session: &Session) -> Result<(), SessionError> {
        self.write(&Self::encode(session))
    }
}
