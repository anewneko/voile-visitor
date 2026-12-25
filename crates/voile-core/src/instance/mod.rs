//! 單一執行個體：同一個設定目錄只讓一個程式開視窗，之後啟動的程式把要開的檔案交給它。
//!
//! 第一個執行個體以 [`InstanceLock::claim`] 鎖住設定目錄下的 `instance.lock`。這是作業系統的檔案鎖，
//! 程序結束或當掉時由作業系統釋放，留下的檔案不會擋住下一次啟動。之後啟動的執行個體鎖不到，
//! 改用 [`hand_over`] 把要開的檔案寫進 `requests` 資料夾，第一個執行個體以 [`take_requests`]
//! 取走（讀完就刪掉），交出的一方用 [`wait_taken`] 確認已被取走。

#[cfg(test)]
mod tests;

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use thiserror::Error;

use crate::draft::write_atomically;
use crate::language::localized;

const LOCK_FILE: &str = "instance.lock";
const REQUEST_DIR: &str = "requests";
const REQUEST_EXTENSION: &str = "json";
const POLL_INTERVAL: Duration = Duration::from_millis(25);

/// 第一個執行個體持有的鎖。drop（或程序結束、當掉）時釋放。
#[derive(Debug)]
pub struct InstanceLock {
    _file: File,
    requests: PathBuf,
}

/// 單一執行個體相關的錯誤。
#[derive(Debug, Error)]
pub enum InstanceError {
    /// 讀寫鎖定檔或交換資料夾失敗。
    #[error("無法存取 {}：{source}", path.display())]
    Io {
        /// 出錯的路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
}

localized! {
    InstanceError {
        Io { path, source } => {
            en: "Couldn't access {path}: {source}",
            ja: "{path} にアクセスできませんでした：{source}",
        },
    }
}

impl InstanceLock {
    /// 嘗試成為設定目錄 `dir` 的第一個執行個體。已有別的執行個體持有鎖時回傳 `None`。
    ///
    /// 會建立 `dir` 與其中的交換資料夾。
    pub fn claim(dir: &Path) -> Result<Option<Self>, InstanceError> {
        let requests = requests_dir(dir);
        fs::create_dir_all(&requests).map_err(|source| io_error(&requests, source))?;
        let path = dir.join(LOCK_FILE);
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|source| io_error(&path, source))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self {
                _file: file,
                requests,
            })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(source)) => Err(io_error(&path, source)),
        }
    }

    /// 交換資料夾：之後啟動的執行個體把要求寫在這裡，要監看它並用 [`take_requests`] 取走。
    pub fn requests(&self) -> &Path {
        &self.requests
    }
}

/// 設定目錄 `dir` 下的交換資料夾。
pub fn requests_dir(dir: &Path) -> PathBuf {
    dir.join(REQUEST_DIR)
}

/// 把要開的檔案交給設定目錄 `dir` 的第一個執行個體，回傳寫出的要求檔。
///
/// `paths` 應該已經是絕對路徑（兩個程序的工作目錄可能不同）；無法以 Unicode 表示的路徑會略過。
/// `paths` 是空的也會寫出要求，表示只要把視窗叫到前面。
pub fn hand_over(dir: &Path, paths: &[PathBuf]) -> Result<PathBuf, InstanceError> {
    let requests = requests_dir(dir);
    fs::create_dir_all(&requests).map_err(|source| io_error(&requests, source))?;
    let texts: Vec<&str> = paths.iter().filter_map(|path| path.to_str()).collect();
    let bytes = serde_json::to_vec(&texts).expect("字串陣列序列化不會失敗");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let file = requests.join(format!(
        "{stamp:024}-{}.{REQUEST_EXTENSION}",
        std::process::id()
    ));
    write_atomically(&file, &bytes).map_err(|source| io_error(&file, source))?;
    Ok(file)
}

/// 等待要求檔 `request` 被取走（被刪掉）。在 `timeout` 內被取走時回傳 `true`。
pub fn wait_taken(request: &Path, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if !request.exists() {
            return true;
        }
        if start.elapsed() >= timeout {
            return false;
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// 取走交換資料夾 `requests` 中所有的要求（讀完就刪掉），依寫入的先後合併要開的檔案。
///
/// 沒有任何要求時回傳 `None`；有要求但沒有檔案時回傳空的清單（只要把視窗叫到前面）。
/// 寫入時間超過 `fresher_than` 的要求（例如上一個執行個體來不及處理的）只刪掉、不採用；
/// 內容損毀的要求也一樣。刪不掉的要求留到下次再取。
pub fn take_requests(requests: &Path, fresher_than: Duration) -> Option<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(requests)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == REQUEST_EXTENSION))
        .collect();
    files.sort();
    let mut taken = None;
    for file in files {
        let fresh = fs::metadata(&file)
            .and_then(|meta| meta.modified())
            .is_ok_and(|modified| modified.elapsed().map_or(true, |age| age <= fresher_than));
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        if fs::remove_file(&file).is_err() {
            continue;
        }
        let Ok(texts) = serde_json::from_slice::<Vec<String>>(&bytes) else {
            continue;
        };
        if fresh {
            taken
                .get_or_insert_with(Vec::new)
                .extend(texts.into_iter().map(PathBuf::from));
        }
    }
    taken
}

fn io_error(path: &Path, source: io::Error) -> InstanceError {
    InstanceError::Io {
        path: path.to_path_buf(),
        source,
    }
}
