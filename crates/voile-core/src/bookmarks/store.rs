use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{Bookmark, BookmarkList, Visit, VisitLog};
use crate::draft::{config_dir, write_atomically};
use crate::language::localized;

const FORMAT_VERSION: u32 = 1;
const BOOKMARKS_FILE: &str = "bookmarks.json";
const VISITS_FILE: &str = "visits.json";
const SET_ASIDE_EXTENSION: &str = "bad";

/// 書籤與閱讀紀錄的存放處：一個資料夾下的 `bookmarks.json` 與 `visits.json`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkStore {
    dir: PathBuf,
}

/// 讀寫書籤或閱讀紀錄的錯誤。
#[derive(Debug, Error)]
pub enum BookmarkError {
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
    BookmarkError {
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
struct BookmarksRef<'a> {
    version: u32,
    bookmarks: &'a [Bookmark],
}

#[derive(Deserialize)]
struct BookmarksData {
    #[serde(default)]
    bookmarks: Vec<Bookmark>,
}

#[derive(Serialize)]
struct VisitsRef<'a> {
    version: u32,
    visits: &'a [Visit],
}

#[derive(Deserialize)]
struct VisitsData {
    #[serde(default)]
    visits: Vec<Visit>,
}

#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

impl BookmarkStore {
    /// 使用指定的資料夾；資料夾在第一次寫入時才建立。
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// 設定目錄（見 [`config_dir`]）。找不到設定目錄時為 `None`。
    pub fn in_config_dir() -> Option<Self> {
        config_dir().map(Self::new)
    }

    /// 書籤檔的路徑。
    pub fn bookmarks_file(&self) -> PathBuf {
        self.dir.join(BOOKMARKS_FILE)
    }

    /// 閱讀紀錄檔的路徑。
    pub fn visits_file(&self) -> PathBuf {
        self.dir.join(VISITS_FILE)
    }

    /// 讀取書籤；檔案不存在時是空的清單。
    pub fn load_bookmarks(&self) -> Result<BookmarkList, BookmarkError> {
        let data: Option<BookmarksData> = read(&self.bookmarks_file())?;
        Ok(BookmarkList::new(
            data.map_or_else(Vec::new, |data| data.bookmarks),
        ))
    }

    /// 寫入書籤（寫暫存檔再改名）。
    pub fn save_bookmarks(&self, list: &BookmarkList) -> Result<(), BookmarkError> {
        let bytes = encode(&BookmarksRef {
            version: FORMAT_VERSION,
            bookmarks: list.entries(),
        });
        write(&self.bookmarks_file(), &bytes)
    }

    /// 讀取閱讀紀錄；檔案不存在時是空的紀錄。
    pub fn load_visits(&self) -> Result<VisitLog, BookmarkError> {
        let data: Option<VisitsData> = read(&self.visits_file())?;
        Ok(VisitLog::new(
            data.map_or_else(Vec::new, |data| data.visits),
        ))
    }

    /// 寫入閱讀紀錄（寫暫存檔再改名）。
    pub fn save_visits(&self, log: &VisitLog) -> Result<(), BookmarkError> {
        let bytes = encode(&VisitsRef {
            version: FORMAT_VERSION,
            visits: log.entries(),
        });
        write(&self.visits_file(), &bytes)
    }

    /// 把無法讀取的檔案 `file` 改名成「原檔名.bad」（蓋掉之前留下的），之後就可以重新寫入。
    /// 回傳改名後的路徑。
    pub fn set_aside(file: &Path) -> Result<PathBuf, BookmarkError> {
        let mut name = file.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(SET_ASIDE_EXTENSION);
        let target = file.with_file_name(name);
        fs::rename(file, &target).map_err(|source| BookmarkError::Io {
            path: file.to_path_buf(),
            source,
        })?;
        Ok(target)
    }
}

impl BookmarkError {
    /// 發生錯誤的檔案。
    pub fn path(&self) -> &Path {
        match self {
            Self::Io { path, .. }
            | Self::Corrupt { path, .. }
            | Self::UnknownVersion { path, .. } => path,
        }
    }
}

fn read<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, BookmarkError> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(BookmarkError::Io {
                path: file.to_path_buf(),
                source,
            });
        }
    };
    let corrupt = |source| BookmarkError::Corrupt {
        path: file.to_path_buf(),
        source,
    };
    let VersionOnly { version } = serde_json::from_slice(&bytes).map_err(corrupt)?;
    if version != FORMAT_VERSION {
        return Err(BookmarkError::UnknownVersion {
            path: file.to_path_buf(),
            version,
        });
    }
    serde_json::from_slice(&bytes).map(Some).map_err(corrupt)
}

fn encode(value: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec_pretty(value).expect("書籤與閱讀紀錄只含字串與數字，序列化不會失敗")
}

fn write(file: &Path, bytes: &[u8]) -> Result<(), BookmarkError> {
    let io_error = |source| BookmarkError::Io {
        path: file.to_path_buf(),
        source,
    };
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(io_error)?;
    }
    write_atomically(file, bytes).map_err(io_error)
}
