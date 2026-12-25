//! 刪除書庫裡的文件與資料夾：一律移到資源回收筒，放不進去時不刪除並說明原因。
//!
//! 不改寫連到它的文件；[`plan_delete`] 先算出會影響哪些東西，給使用者確認。

mod contents;
mod recycle;

#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::graph::{backlinks, documents_into};
use crate::language::{Reason, localized};
use crate::library::{Library, LibraryEntry, LibraryError, Registry, library_within};

pub use contents::Contents;
pub use recycle::{Recycle, RecycleError, RecycleFault, recycle};

const PATIENCE: Duration = Duration::from_secs(3);
const PAUSE: Duration = Duration::from_millis(100);

/// 無法刪除的原因。
#[derive(Debug, Error)]
pub enum DeleteError {
    /// 不在任何書庫內。
    #[error("{} 不在任何書庫內", path.display())]
    NotInLibrary {
        /// 要刪除的路徑。
        path: PathBuf,
    },
    /// 是書庫的根目錄，或裡面有另一個書庫的根目錄。
    #[error("資料夾裡有書庫「{name}」，請先移除那個書庫")]
    HoldsLibrary {
        /// 書庫的名稱。
        name: String,
    },
    /// 讀取失敗（含不存在）。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 要刪除的路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 沒有放進資源回收筒。
    #[error(transparent)]
    Recycle(#[from] RecycleError),
}

localized! {
    DeleteError {
        NotInLibrary { path } => {
            en: "{path} isn't in any library",
            ja: "{path} はどのライブラリにも含まれていません",
        },
        HoldsLibrary { name } => {
            en: "The folder contains the library \"{name}\". Remove that library first.",
            ja: "フォルダーの中にライブラリ「{name}」があります。先にそのライブラリの登録を解除\
                 してください。",
        },
        Read { path, source } => {
            en: "Couldn't read {path}: {source}",
            ja: "{path} を読み取れませんでした：{source}",
        },
        Recycle(error) => { en: "{error}", ja: "{error}" },
    }
}

/// 刪除前算好、要給使用者確認的內容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletePlan {
    /// 要刪除的文件或資料夾。
    pub path: PathBuf,
    /// 資料夾裡有什麼；文件為 `None`。
    pub contents: Option<Contents>,
    /// 有幾份文件連到它（資料夾是外面的文件連到裡面，含圖片）；索引無法讀取時是原因。
    pub referrers: Result<usize, Reason>,
}

/// 規劃刪除書庫內的文件或資料夾 `path`：數出內容與連到它的文件。只會先更新索引，不動檔案。
pub fn plan_delete(registry: &Registry, path: &Path) -> Result<DeletePlan, DeleteError> {
    let (entry, is_folder) = check(registry, path)?;
    let referrers = if is_folder {
        documents_into(registry, entry, path).map_err(Reason::new)
    } else {
        refresh(registry, entry)
            .and_then(|()| backlinks(registry, path))
            .map(|found| found.map_or(0, |found| found.len()))
            .map_err(Reason::new)
    };
    Ok(DeletePlan {
        path: path.to_path_buf(),
        contents: is_folder.then(|| contents::contents_of(path)),
        referrers,
    })
}

/// 用 `bin`（正式使用是 [`recycle`]）把書庫內的文件或資料夾移到資源回收筒，並更新索引。
///
/// 資料夾剛停止監看時系統可能暫時拒絕，會重試幾秒。索引更新失敗時回傳原因，之後的掃描會補上。
pub fn delete(
    registry: &Registry,
    path: &Path,
    bin: Recycle,
) -> Result<Option<Reason>, DeleteError> {
    let (entry, is_folder) = check(registry, path)?;
    let started = Instant::now();
    loop {
        match bin(path) {
            Ok(_) => break,
            Err(RecycleError::Failed(_)) if is_folder && started.elapsed() < PATIENCE => {
                thread::sleep(PAUSE);
            }
            Err(error) => return Err(error.into()),
        }
    }
    let updated = Library::open(entry, &registry.index_file(entry))
        .and_then(|mut library| library.apply(&[path.to_path_buf()]));
    Ok(updated.err().map(Reason::new))
}

fn check<'a>(registry: &'a Registry, path: &Path) -> Result<(&'a LibraryEntry, bool), DeleteError> {
    let entry = registry
        .library_of(path)
        .ok_or_else(|| DeleteError::NotInLibrary {
            path: path.to_path_buf(),
        })?;
    if let Some(inner) = library_within(registry, path) {
        return Err(DeleteError::HoldsLibrary { name: inner.name() });
    }
    let meta = fs::symlink_metadata(path).map_err(|source| DeleteError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    Ok((entry, meta.is_dir()))
}

fn refresh(registry: &Registry, entry: &LibraryEntry) -> Result<(), LibraryError> {
    Library::open(entry, &registry.index_file(entry))?
        .scan(|_| {})
        .map(drop)
}
