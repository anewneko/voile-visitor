use std::path::{Path, PathBuf};

use super::index::{Index, Opened};
use super::query::{self, IndexedDocument};
use super::registry::LibraryEntry;
use super::{LibraryError, Progress, ScanReport};
use super::{moves, scan};
use crate::draft::ContentHash;

/// 開啟中的書庫：登錄資料與它的索引。
///
/// 索引是 SQLite（WAL 模式），多個程式（GUI 與 MCP）可以同時開啟同一個書庫；寫入時互相等待。
/// 所有更新都依檔案目前的狀態寫入，重複處理同一個變動結果相同。
pub struct Library {
    entry: LibraryEntry,
    index: Index,
    rebuilt: bool,
}

impl Library {
    /// 開啟書庫的索引檔 `index_file`（見 [`super::Registry::index_file`]）；不存在時建立。
    ///
    /// 索引損毀、格式版本不符或屬於別的根目錄時，清空重建（只是快取，不會遺失資料），
    /// 之後要呼叫 [`Library::scan`] 重新掃描。
    pub fn open(entry: &LibraryEntry, index_file: &Path) -> Result<Self, LibraryError> {
        let (index, opened) = Index::open(index_file, entry.root())?;
        Ok(Self {
            entry: entry.clone(),
            index,
            rebuilt: opened == Opened::Rebuilt,
        })
    }

    /// 登錄資料。
    pub fn entry(&self) -> &LibraryEntry {
        &self.entry
    }

    /// 開啟時索引是否因損毀或版本不符而被清空重建。
    pub fn was_rebuilt(&self) -> bool {
        self.rebuilt
    }

    /// 比對根目錄下的所有 Markdown 檔與索引：新增、更新大小或修改時間有變的檔、刪除已不存在的檔。
    ///
    /// 讀檔期間以 `progress` 回報進度。根目錄不存在或讀不到時回傳 [`LibraryError::Unavailable`]，
    /// 索引不變。
    pub fn scan(&mut self, progress: impl FnMut(Progress)) -> Result<ScanReport, LibraryError> {
        let mut progress = progress;
        scan::reconcile(&mut self.index, self.entry.root(), "", false, &mut progress)
    }

    /// 清空索引後重新讀取所有檔案。
    pub fn rebuild(&mut self, progress: impl FnMut(Progress)) -> Result<ScanReport, LibraryError> {
        let mut progress = progress;
        scan::reconcile(&mut self.index, self.entry.root(), "", true, &mut progress)
    }

    /// 依檔案監看回報的路徑更新索引（見 [`crate::watch::Watcher`]）。
    ///
    /// Markdown 檔：重新讀取或移除。資料夾（或已不存在的資料夾）：重新比對底下的檔案，
    /// 涵蓋整個資料夾改名、搬移、刪除。根目錄本身：重新比對整個書庫。書庫外、跳過的資料夾內、
    /// 其他副檔名的路徑都忽略。
    pub fn apply(&mut self, changed: &[PathBuf]) -> Result<ScanReport, LibraryError> {
        scan::apply(&mut self.index, self.entry.root(), changed)
    }

    /// 索引中的文件數。
    pub fn count(&self) -> Result<usize, LibraryError> {
        query::count(&self.index)
    }

    /// 索引中已歸檔（frontmatter `archived: true`）的文件數。
    pub fn archived_count(&self) -> Result<usize, LibraryError> {
        query::archived_count(&self.index)
    }

    /// 索引中的所有文件，依路徑排序。
    pub fn documents(&self) -> Result<Vec<IndexedDocument>, LibraryError> {
        query::documents(&self.index, self.entry.root())
    }

    /// 索引中的一份文件；不在書庫內或沒有被索引時為 `None`。
    pub fn document(&self, path: &Path) -> Result<Option<IndexedDocument>, LibraryError> {
        match self.entry.relative(path) {
            Some(relative) if !relative.is_empty() => {
                query::document(&self.index, self.entry.root(), &relative)
            }
            _ => Ok(None),
        }
    }

    pub(crate) fn record_move(
        &self,
        from: &Path,
        to: &Path,
        base: ContentHash,
    ) -> Result<Option<i64>, LibraryError> {
        let relative = |path| self.entry.relative(path).filter(|path| !path.is_empty());
        match (relative(from), relative(to)) {
            (Some(from), Some(to)) => moves::record(&self.index, &from, &to, base).map(Some),
            _ => Ok(None),
        }
    }

    pub(crate) fn record_moves(
        &self,
        moves: &[(PathBuf, PathBuf, ContentHash)],
    ) -> Result<Vec<i64>, LibraryError> {
        let failed = |error| self.index.error(error);
        let transaction = self.index.connection().unchecked_transaction();
        let transaction = transaction.map_err(failed)?;
        let mut ids = Vec::new();
        for (from, to, base) in moves {
            ids.extend(self.record_move(from, to, *base)?);
        }
        transaction.commit().map_err(failed)?;
        Ok(ids)
    }

    pub(crate) fn forget_move(&self, id: i64) -> Result<(), LibraryError> {
        moves::forget(&self.index, id)
    }

    /// 清空索引（不重新掃描）。
    pub fn clear(&mut self) -> Result<(), LibraryError> {
        self.index.clear()
    }
}
