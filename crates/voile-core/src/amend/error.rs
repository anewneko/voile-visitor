use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::create::NameError;
use crate::privacy::PrivacyChanged;

/// 無法修改或建立文件的原因。發生錯誤時不會寫入任何東西。
#[derive(Debug, Error)]
pub enum AmendError {
    /// 沒有給要找的文字。
    #[error("old_text 不能是空的")]
    NoOldText,
    /// 要換掉的文字包含防窺的內容，或其中一部分。
    #[error("old_text 不能包含防窺的內容（已遮蔽的部分），請只選它前面或後面的文字")]
    CoversPrivate,
    /// 文件裡沒有要找的文字。
    #[error("找不到 old_text。文字要和 read_book 回傳的全文完全相同（含空白與標點）")]
    NotFound,
    /// 要找的文字不只一處。
    #[error("old_text 出現了 {0} 次，請多包含前後的文字，讓它只出現一次")]
    Ambiguous(usize),
    /// 新舊文字相同。
    #[error("new_text 和 old_text 相同，沒有要修改的地方")]
    Unchanged,
    /// 沒有要加入的內容。
    #[error("沒有要加入的內容")]
    NoText,
    /// 找不到章節。
    #[error("找不到章節「{wanted}」。{}", list_headings(headings))]
    NoSection {
        /// 呼叫端給的章節。
        wanted: String,
        /// 文件的標題與錨點。
        headings: Vec<String>,
    },
    /// 有好幾個同名的章節。
    #[error("有 {} 個章節叫「{wanted}」，請改用錨點指定：{}", anchors.len(), anchors.join("、"))]
    ManySections {
        /// 呼叫端給的章節。
        wanted: String,
        /// 這些章節的錨點。
        anchors: Vec<String>,
    },
    /// 加入的內容會和原本的內容混在一起。
    #[error(
        "加入的內容會和前後的內容混在一起，沒有寫入。可能是內容開頭有縮排、內容裡有沒有結尾的程式碼區塊，\
或這一節的最後是沒有結尾的程式碼區塊"
    )]
    Merges,
    /// 會影響防窺。
    #[error(
        "這個修改會影響使用者的防窺（>!…!<），或無法確定不會影響，沒有寫入。\
不能加入、移除或改變防窺；和防窺在同一段（清單是同一項、表格是同一格、程式碼是同一行）的文字，\
兩段防窺之間的不能改，前後的文字含有 ` < > [ ] | ) 時也不能改；\
文件有防窺時，也不能新增或修改連結定義（[名稱]: 網址）。可以改其他段落，或請使用者自己修改這一段"
    )]
    Private(#[from] PrivacyChanged),
    /// 新文件的內容含有沒有生效的防窺。
    #[error(
        "內容有 {0} 處防窺沒有生效，沒有建立檔案。>! 和 !< 要在同一行，不能寫在標題裡，下一行不能緊接 --- 或 ==="
    )]
    Exposed(usize),
    /// 新文件的內容是遮蔽後的文字。
    #[error("內容含有「>!（已遮蔽）!<」，這是遮蔽後的文字，不是防窺的原文，沒有建立檔案")]
    MaskedContent,
    /// 新文件的位置不能用。
    #[error("不能在「{relative}」建立文件：{reason}")]
    BadPath {
        /// 呼叫端給的路徑。
        relative: String,
        /// 原因。
        reason: String,
    },
    /// 新文件的位置已經有檔案。
    #[error("{} 已經存在，沒有覆蓋；請換一個檔名", path.display())]
    Exists {
        /// 已經存在的路徑。
        path: PathBuf,
    },
    /// 檔案和讀取時不同。
    #[error("檔案在讀取之後被修改、移動或刪除，沒有寫入。請重新讀取")]
    Changed,
    /// 檔案不是 UTF-8 文字。
    #[error("{} 不是 UTF-8 文字，無法修改", path.display())]
    NotUtf8 {
        /// 檔案路徑。
        path: PathBuf,
    },
    /// 讀取檔案失敗。
    #[error("無法讀取 {}：{source}", path.display())]
    Read {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
    /// 寫入失敗；原檔維持原樣。
    #[error("無法寫入 {}：{source}", path.display())]
    Write {
        /// 檔案路徑。
        path: PathBuf,
        /// 底層的 I/O 錯誤。
        source: io::Error,
    },
}

impl AmendError {
    pub(super) fn bad_name(relative: &str, error: &NameError) -> Self {
        Self::BadPath {
            relative: relative.to_owned(),
            reason: error.to_string(),
        }
    }
}

fn list_headings(headings: &[String]) -> String {
    if headings.is_empty() {
        return "這份文件沒有標題，請改用 edit_book".to_owned();
    }
    format!("文件的章節：{}", headings.join("、"))
}
