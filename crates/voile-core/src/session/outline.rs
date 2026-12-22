use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 跨文件大綱分頁的位置、資料夾、收合的項目、篩選字。和書庫分頁一樣不放在 [`super::Session::tabs`] 裡；
/// 重開時重新讀取索引。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineTabState {
    /// 在分頁列中的位置，把所有特殊分頁都算進去（0 是最左邊）；超過分頁數時放在最後。
    pub position: usize,
    /// 是否為目前分頁；是的話 [`super::Session::active`] 為 `None`。不是時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
    /// 列出大綱的資料夾（絕對路徑，可以是書庫根目錄）。
    pub folder: PathBuf,
    /// 收合的文件與標題；預設全部展開，所以只記收合的。沒有時不寫出。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<OutlineNode>,
    /// 篩選文字；沒有時不寫出。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub filter: String,
    /// 是否包含已歸檔的文件；不包含時不寫出。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
}

/// 大綱中的一個項目：一份文件，或文件中的一個標題。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OutlineNode {
    /// 文件的絕對路徑。
    pub path: PathBuf,
    /// 標題的錨點；指整份文件時為 `None`，也不寫出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
}

impl OutlineNode {
    /// 整份文件。
    pub fn document(path: PathBuf) -> Self {
        Self { path, anchor: None }
    }

    /// 文件中的一個標題。
    pub fn heading(path: PathBuf, anchor: String) -> Self {
        Self {
            path,
            anchor: Some(anchor),
        }
    }
}
