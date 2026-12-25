use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Create {
        Document => "新增檔案",
        DocumentName => "檔案名稱",
        DocumentNote => "沒有輸入 .md 或 .markdown 時，會自動加上 .md。",
        Folder => "新增資料夾",
        FolderName => "資料夾名稱",
        FolderNote => "只建立資料夾，不會開啟任何文件。",
        Submit => "建立",
        SuggestedName => "未命名.md",
    }

    pub(crate) enum Notice {
        Created { path: String } => "已新增：{path}",
        CreatedLocked { path: String } =>
            "已新增：{path}。這個分頁已鎖定編輯，按 Ctrl+E 解除後才能輸入",
        CreatedNotOpened { path: String } => "已新增：{path}，但沒有開啟",
        CreatedNotOpenedBecause { path: String, reason: Phrase } =>
            "已新增：{path}，但沒有開啟：{reason}",
        Failed { error: Phrase } => "沒有新增檔案：{error}",
    }
}
