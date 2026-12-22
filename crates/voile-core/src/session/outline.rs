use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 大綱彈窗的資料夾、收合的項目、篩選字。舊檔的大綱分頁另有 `position`、`active`，讀取時略過；
/// 再開彈窗時重新讀取索引。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineDialogState {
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
