use std::path::{Path, PathBuf};

use crate::graph::same_path;
use crate::link::slug;

/// 改動後的位置：文件與其中的錨點。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// 文件路徑（絕對路徑）。
    pub path: PathBuf,
    /// 錨點（不含 `#`）；指向整份文件時為 `None`。
    pub anchor: Option<String>,
}

impl Destination {
    pub(crate) fn new(path: &Path, anchor: Option<&str>) -> Self {
        Self {
            path: path.to_path_buf(),
            anchor: anchor.map(str::to_owned),
        }
    }
}

/// 一份內容被改動的文件：改動前的每個標題錨點各自到了哪裡。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentMap {
    /// 改動前的路徑。
    pub path: PathBuf,
    /// 文件本身（不帶錨點的連結）要改連到的地方；文件沒有被刪除或轉址時為 `None`。
    pub replaced_by: Option<Destination>,
    /// 改動前依序的每個標題錨點，與它改動後的位置（沒有變動的也列出）。
    pub headings: Vec<(String, Destination)>,
}

/// 查詢 [`AnchorMap`] 的結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// 不是被改動的文件，或位置沒有變。
    Unchanged,
    /// 位置變了。
    Moved(Destination),
    /// 被改動的文件中找不到這個錨點（原本就是斷鏈）；文件本身換了位置時附上新路徑（錨點不動）。
    Unknown(Option<Destination>),
}

/// 錨點對照表：搬移、拆分、合併前的每個 (文件, 錨點) 對到改動後的 (文件, 錨點)。
///
/// 連結、分頁歷史、書籤都用它換到新位置。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnchorMap {
    /// 每份被改動內容的文件。
    pub documents: Vec<DocumentMap>,
}

impl AnchorMap {
    /// `path` 中的 `anchor`（`None` 是文件本身）改動後的位置。
    ///
    /// 錨點先找完全相同的，找不到時把它當成標題文字轉成錨點再找（同 [`crate::link::find_anchor`]）。
    pub fn lookup(&self, path: &Path, anchor: Option<&str>) -> Lookup {
        let Some(document) = self
            .documents
            .iter()
            .find(|document| same_path(&document.path, path))
        else {
            return Lookup::Unchanged;
        };
        let Some(anchor) = anchor else {
            return document
                .replaced_by
                .clone()
                .map_or(Lookup::Unchanged, Lookup::Moved);
        };
        let exact = document.headings.iter().find(|(name, _)| name == anchor);
        let found = exact.or_else(|| {
            let wanted = slug(anchor);
            document.headings.iter().find(|(name, _)| *name == wanted)
        });
        match found {
            Some((name, destination)) => {
                let same = same_path(&destination.path, path)
                    && destination.anchor.as_deref() == Some(name.as_str());
                if same {
                    Lookup::Unchanged
                } else {
                    Lookup::Moved(destination.clone())
                }
            }
            None => Lookup::Unknown(document.replaced_by.as_ref().map(|replaced| Destination {
                path: replaced.path.clone(),
                anchor: Some(anchor.to_owned()),
            })),
        }
    }

    /// 同 [`AnchorMap::lookup`]，但只回傳有變動的新位置（找不到錨點、文件換了位置時是新路徑加原本的錨點）。
    pub fn moved(&self, path: &Path, anchor: Option<&str>) -> Option<Destination> {
        match self.lookup(path, anchor) {
            Lookup::Moved(destination) | Lookup::Unknown(Some(destination)) => Some(destination),
            Lookup::Unchanged | Lookup::Unknown(None) => None,
        }
    }

    /// 被刪除或改成轉址的文件，與它的內容現在所在的位置。
    pub fn replaced(&self) -> impl Iterator<Item = (&Path, &Destination)> {
        self.documents.iter().filter_map(|document| {
            document
                .replaced_by
                .as_ref()
                .map(|destination| (document.path.as_path(), destination))
        })
    }

    pub(crate) fn document_mut(&mut self, path: &Path) -> Option<&mut DocumentMap> {
        self.documents
            .iter_mut()
            .find(|document| same_path(&document.path, path))
    }
}
