use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::hash::ContentHash;
use super::write::write_atomically;
use crate::disk::reach;
use crate::language::localized;

const FORMAT_VERSION: u32 = 1;
const EXTENSION: &str = "json";

/// 一份文件未存的編輯。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// 文件路徑（絕對路徑）。
    pub path: PathBuf,
    /// 開始編輯時原檔的雜湊值。
    pub base: ContentHash,
    /// 編輯後的完整原始文字（換行、BOM 原樣保留）。
    pub text: String,
    /// 寫入草稿的時間（Unix 秒）。
    pub saved_at: u64,
}

/// 開檔時，草稿與原檔目前內容的關係。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// 原檔沒有被改過：直接還原草稿。
    Restore,
    /// 草稿內容與原檔相同：草稿已沒有用處，可以刪除。
    Obsolete,
    /// 原檔在草稿之後被外部修改：要讓使用者選擇。
    Conflict,
}

impl Draft {
    /// 新的草稿，時間記為現在。
    pub fn new(path: PathBuf, base: ContentHash, text: String) -> Self {
        let saved_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        Self {
            path,
            base,
            text,
            saved_at,
        }
    }

    /// 依原檔目前的內容判斷要還原、刪除，還是讓使用者選擇。
    pub fn recovery(&self, current: &str) -> Recovery {
        if self.text == current {
            Recovery::Obsolete
        } else if ContentHash::of(current) == self.base {
            Recovery::Restore
        } else {
            Recovery::Conflict
        }
    }
}

/// 草稿存放處：一個資料夾，每份文件一個 JSON 檔，檔名由文件路徑決定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftStore {
    dir: PathBuf,
}

/// 草稿讀寫的錯誤。
#[derive(Debug, Error)]
pub enum DraftError {
    /// 讀寫草稿檔失敗。
    #[error("無法存取草稿 {}：{source}", path.display())]
    Io {
        /// 草稿檔路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 草稿檔內容損毀或格式不符。
    #[error("草稿 {} 已損毀：{source}", path.display())]
    Corrupt {
        /// 草稿檔路徑。
        path: PathBuf,
        /// 解析錯誤。
        source: serde_json::Error,
    },
}

localized! {
    DraftError {
        Io { path, source } => {
            en: "Couldn't access the draft {path}: {source}",
            ja: "下書き {path} にアクセスできませんでした：{source}",
        },
        Corrupt { path, source } => {
            en: "The draft {path} is corrupted: {source}",
            ja: "下書き {path} が破損しています：{source}",
        },
    }
}

#[derive(Serialize, Deserialize)]
struct DraftFile {
    version: u32,
    #[serde(flatten)]
    draft: Draft,
}

impl DraftStore {
    /// 使用指定資料夾；資料夾在第一次寫入時才建立。
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// 草稿資料夾。
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 寫入草稿（取代同一份文件的舊草稿）。
    pub fn save(&self, draft: &Draft) -> Result<(), DraftError> {
        let file = self.file_for(&draft.path);
        let io_error = |source| DraftError::Io {
            path: file.clone(),
            source,
        };
        fs::create_dir_all(&self.dir).map_err(io_error)?;
        let json = serde_json::to_vec(&DraftFile {
            version: FORMAT_VERSION,
            draft: draft.clone(),
        })
        .expect("草稿只含字串與數字，序列化不會失敗");
        write_atomically(&file, &json).map_err(io_error)
    }

    /// 讀取文件的草稿；沒有草稿時為 `None`。
    pub fn load(&self, path: &Path) -> Result<Option<Draft>, DraftError> {
        let file = self.file_for(path);
        let draft = match read_draft(&file)? {
            Some(draft) if same_key(&draft.path, path) => Some(draft),
            Some(_) | None => None,
        };
        Ok(draft)
    }

    /// 刪除文件的草稿；本來就沒有草稿也算成功。
    pub fn remove(&self, path: &Path) -> Result<(), DraftError> {
        let file = self.file_for(path);
        reach(&file);
        match fs::remove_file(&file) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => {
                Err(DraftError::Io { path: file, source })
            }
            _ => Ok(()),
        }
    }

    /// 所有可讀的草稿，最新的在前；損毀的草稿檔略過。
    pub fn list(&self) -> Result<Vec<Draft>, DraftError> {
        reach(&self.dir);
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(DraftError::Io {
                    path: self.dir.clone(),
                    source,
                });
            }
        };
        let mut drafts: Vec<Draft> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|file| file.extension().is_some_and(|ext| ext == EXTENSION))
            .filter_map(|file| read_draft(&file).ok().flatten())
            .collect();
        drafts.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(a.path.cmp(&b.path)));
        Ok(drafts)
    }

    fn file_for(&self, path: &Path) -> PathBuf {
        let name = ContentHash::of(path_key(path)).to_hex();
        self.dir.join(format!("{name}.{EXTENSION}"))
    }
}

fn read_draft(file: &Path) -> Result<Option<Draft>, DraftError> {
    reach(file);
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(DraftError::Io {
                path: file.to_path_buf(),
                source,
            });
        }
    };
    let parsed: DraftFile =
        serde_json::from_slice(&bytes).map_err(|source| DraftError::Corrupt {
            path: file.to_path_buf(),
            source,
        })?;
    Ok((parsed.version == FORMAT_VERSION).then_some(parsed.draft))
}

fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.into_owned()
    }
}

fn same_key(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}
