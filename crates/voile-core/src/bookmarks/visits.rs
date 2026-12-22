use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::display_title;
use super::filter::matches;
use crate::document::Document;
use crate::library::Metadata;
use crate::watch::{path_key, same_path};

/// 閱讀紀錄最多保留的文件數；超過時捨棄最久沒讀的。
pub const VISIT_LIMIT: usize = 500;

/// 閱讀紀錄中的一份文件：最後一次閱讀的時間。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    /// 文件路徑（絕對路徑）。
    pub path: PathBuf,
    /// 閱讀當時文件的標題（frontmatter 的 `title` 或第一個一級標題，見 [`Metadata`]）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 最後一次閱讀的時間（Unix 秒）。
    #[serde(default)]
    pub at: u64,
}

impl Visit {
    /// 在時間 `at` 閱讀了文件。
    pub fn new(path: PathBuf, document: &Document, at: u64) -> Self {
        Self {
            path,
            title: Metadata::parse(document.source()).title,
            at,
        }
    }

    /// 顯示用的名稱：文件標題，沒有時用檔名（不含副檔名）。
    pub fn display_title(&self) -> String {
        display_title(&self.path, self.title.as_deref())
    }

    /// 是否符合篩選文字：規則同 [`crate::bookmarks::Bookmark::matches`]，比對名稱與路徑。
    pub fn matches(&self, filter: &str) -> bool {
        matches(
            filter,
            &[&self.display_title(), &self.path.to_string_lossy()],
        )
    }
}

/// 閱讀紀錄：每份文件一筆，最近讀的在前面，最多 [`VISIT_LIMIT`] 筆。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VisitLog {
    entries: Vec<Visit>,
}

impl VisitLog {
    /// 由各筆紀錄組成（依時間由新到舊重新排列）；同一份文件只留最新的一筆，超過上限的捨棄。
    pub fn new(mut entries: Vec<Visit>) -> Self {
        entries.sort_by_key(|visit| Reverse(visit.at));
        let mut log = Self { entries };
        log.dedup();
        log
    }

    /// 所有紀錄，最近讀的在前面。
    pub fn entries(&self) -> &[Visit] {
        &self.entries
    }

    /// 記下一次閱讀：放在最前面，同一份文件原本的那一筆移除。
    pub fn record(&mut self, visit: Visit) {
        self.remove(&visit.path);
        self.entries.insert(0, visit);
        self.entries.truncate(VISIT_LIMIT);
    }

    /// 移除文件的紀錄；回傳是否有移除。
    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        self.entries.retain(|visit| !same_path(&visit.path, path));
        self.entries.len() != before
    }

    /// 清除全部紀錄。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 文件從 `from` 被移到 `to` 後，把紀錄換到新路徑（時間照舊）。`to` 原本就有紀錄時保留較新的
    /// 那一筆。回傳是否有改變。
    pub fn relocate(&mut self, from: &Path, to: &Path) -> bool {
        let mut changed = false;
        for visit in &mut self.entries {
            if same_path(&visit.path, from) {
                visit.path = to.to_path_buf();
                changed = true;
            }
        }
        if changed {
            self.dedup();
        }
        changed
    }

    /// 沒有任何紀錄。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 紀錄筆數。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    fn dedup(&mut self) {
        let mut seen = HashSet::new();
        self.entries
            .retain(|visit| seen.insert(path_key(&visit.path)));
        self.entries.truncate(VISIT_LIMIT);
    }
}
