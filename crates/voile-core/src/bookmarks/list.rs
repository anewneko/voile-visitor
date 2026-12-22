use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::display_title;
use super::filter::matches;
use crate::document::Document;
use crate::library::Metadata;
use crate::link::anchors;
use crate::watch::{path_key, same_path};

/// 一個書籤：一份文件，可以指向文件中的某個章節。一份文件只有一個書籤。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    /// 文件路徑（絕對路徑）。
    pub path: PathBuf,
    /// 開啟時要跳到的標題錨點（不含 `#`）；指向整份文件時為 `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// 錨點所指標題的文字（加入當時的寫法，顯示用）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// 加入當時文件的標題（frontmatter 的 `title` 或第一個一級標題，見 [`Metadata`]）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 加入的時間（Unix 秒）。
    #[serde(default)]
    pub added: u64,
}

impl Bookmark {
    /// 為文件建立書籤，指向畫面頂端第 `top` 個區塊所在的章節（區塊本身或它之前最近的標題）。
    /// `top` 是 0（在文件開頭），或在第一個標題之前時，指向整份文件。
    pub fn capture(path: PathBuf, document: &Document, top: usize, added: u64) -> Self {
        let heading = anchors(document)
            .into_iter()
            .take_while(|anchor| anchor.block <= top)
            .last()
            .filter(|_| top > 0);
        let section = heading
            .as_ref()
            .and_then(|anchor| document.blocks().get(anchor.block))
            .and_then(|block| block.heading_text())
            .map(|text| text.trim().to_owned());
        Self {
            path,
            anchor: heading.map(|anchor| anchor.name),
            section,
            title: Metadata::parse(document.source()).title,
            added,
        }
    }

    /// 顯示用的名稱：文件標題，沒有時用檔名（不含副檔名）。
    pub fn display_title(&self) -> String {
        display_title(&self.path, self.title.as_deref())
    }

    /// 是否符合篩選文字：以空白分開的每個詞（引號包住的算一個詞，見
    /// [`crate::search::terms`]）都出現在名稱、章節或路徑中，不分大小寫。空白的篩選文字都符合。
    pub fn matches(&self, filter: &str) -> bool {
        matches(
            filter,
            &[
                &self.display_title(),
                self.section.as_deref().unwrap_or_default(),
                &self.path.to_string_lossy(),
            ],
        )
    }
}

/// 所有書籤，最新加入的在前面。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookmarkList {
    entries: Vec<Bookmark>,
}

impl BookmarkList {
    /// 由各書籤組成清單（依給的順序）；同一份文件有多個書籤時只留第一個。
    pub fn new(entries: Vec<Bookmark>) -> Self {
        let mut list = Self { entries };
        list.dedup();
        list
    }

    /// 所有書籤，最新加入的在前面。
    pub fn entries(&self) -> &[Bookmark] {
        &self.entries
    }

    /// 文件的書籤；沒有時為 `None`。
    pub fn get(&self, path: &Path) -> Option<&Bookmark> {
        self.entries
            .iter()
            .find(|bookmark| same_path(&bookmark.path, path))
    }

    /// 文件是否有書籤。
    pub fn contains(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    /// 加入書籤，放在最前面；同一份文件已有書籤時取代它。
    pub fn add(&mut self, bookmark: Bookmark) {
        self.remove(&bookmark.path);
        self.entries.insert(0, bookmark);
    }

    /// 移除文件的書籤；回傳是否有移除。
    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|bookmark| !same_path(&bookmark.path, path));
        self.entries.len() != before
    }

    /// 文件從 `from` 被移到 `to` 後，把書籤換到新路徑（錨點、時間照舊）。`to` 原本就有書籤時保留
    /// 排在前面的那一個。回傳是否有改變。
    pub fn relocate(&mut self, from: &Path, to: &Path) -> bool {
        let mut changed = false;
        for bookmark in &mut self.entries {
            if same_path(&bookmark.path, from) {
                bookmark.path = to.to_path_buf();
                changed = true;
            }
        }
        if changed {
            self.dedup();
        }
        changed
    }

    /// 文件內容被搬移、拆分或合併後，依 `remap` 把書籤的 (路徑, 錨點) 換到新位置（`remap` 對沒有
    /// 變動的書籤回傳 `None`）。換成沒有錨點時一併清掉章節文字。新位置原本就有書籤時保留排在前面的
    /// 那一個。回傳是否有改變。
    pub fn remap(
        &mut self,
        remap: impl Fn(&Path, Option<&str>) -> Option<(PathBuf, Option<String>)>,
    ) -> bool {
        let mut changed = false;
        for bookmark in &mut self.entries {
            let Some((path, anchor)) = remap(&bookmark.path, bookmark.anchor.as_deref()) else {
                continue;
            };
            if anchor.is_none() {
                bookmark.section = None;
            }
            bookmark.path = path;
            bookmark.anchor = anchor;
            changed = true;
        }
        if changed {
            self.dedup();
        }
        changed
    }

    /// 沒有任何書籤。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 書籤數。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    fn dedup(&mut self) {
        let mut seen = HashSet::new();
        self.entries
            .retain(|bookmark| seen.insert(path_key(&bookmark.path)));
    }
}
