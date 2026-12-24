#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod shell;

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::language::Localized;

/// 把一個檔案或資料夾（絕對路徑）放進資源回收筒的函式，成功時回傳它在回收筒裡的位置。
///
/// 正式使用 [`recycle`]；測試換成別的函式，才不會動到使用者的資源回收筒。
pub type Recycle = fn(&Path) -> Result<PathBuf, RecycleError>;

/// 沒有放進資源回收筒的原因。除了 [`RecycleError::Destroyed`]，檔案都還在原處。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RecycleError {
    /// 這個位置沒有資源回收筒，例如網路磁碟、部分隨身碟。
    #[error("這個位置沒有資源回收筒（例如網路磁碟），刪除後無法復原，所以沒有刪除")]
    Unsupported,
    /// 系統設定成刪除時不經過資源回收筒。
    #[error("系統設定成直接刪除、不經過資源回收筒，刪除後無法復原，所以沒有刪除")]
    Disabled,
    /// 比資源回收筒的容量還大。
    #[error("大小超過資源回收筒的容量，放不進去，所以沒有刪除")]
    TooBig,
    /// 系統拒絕，例如檔案正被其他程式使用、沒有權限。
    #[error("系統無法把它移到資源回收筒：{0}")]
    Failed(RecycleFault),
    /// 系統沒有照要求放進資源回收筒，已經直接刪除。
    #[error("系統沒有把它放進資源回收筒，已經直接刪除，無法從資源回收筒還原")]
    Destroyed,
}

impl Localized for RecycleError {}

/// 系統拒絕移到資源回收筒的原因。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RecycleFault {
    /// 系統的說明，維持原文。
    #[error("{0}")]
    System(String),
    /// 系統沒有說明。
    #[error("可能有其他程式正在使用，或沒有權限")]
    Unexplained,
    /// 系統只給了錯誤代碼。
    #[error("可能有其他程式正在使用，或沒有權限（代碼 0x{0:08X}）")]
    Code(u32),
    /// 執行刪除的背景工作意外結束。
    #[error("背景工作意外結束")]
    Interrupted,
}

impl Localized for RecycleFault {}

/// 用 Windows 的資源回收筒實作 [`Recycle`]。確定放得進去才刪除，放不進去時檔案留在原處。
#[cfg(windows)]
pub fn recycle(path: &Path) -> Result<PathBuf, RecycleError> {
    settings::check(path)?;
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| shell::recycle(path));
        worker
            .join()
            .unwrap_or(Err(RecycleError::Failed(RecycleFault::Interrupted)))
    })
}

/// 這個平台沒有支援的資源回收筒，一律回傳 [`RecycleError::Unsupported`]。
#[cfg(not(windows))]
pub fn recycle(_path: &Path) -> Result<PathBuf, RecycleError> {
    Err(RecycleError::Unsupported)
}
