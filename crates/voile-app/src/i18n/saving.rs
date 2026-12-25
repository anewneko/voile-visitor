use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Closing {
        Title => "關閉分頁",
        Question { count: usize } => "要關閉 {count} 個分頁嗎？",
        Unsaved { count: usize } => "{count} 個分頁有未存的變更，草稿會保留，重開檔案時會還原。",
        Close => "關閉",
        Cancel => "取消",
    }

    pub(crate) enum Draft {
        NoFolder => "找不到應用程式設定目錄，無法寫入草稿",
        CannotWrite => "無法寫入草稿",
        Restored { path: String } => "已還原上次未存的變更：{path}",
        NoneClosed { error: Phrase } => "無法保留草稿，沒有關閉任何分頁：{error}",
        Clashing { name: String } =>
            "沒有關閉任何分頁：「{name}」開在多個分頁、內容不同，草稿只能保留一份。請先儲存或個別關閉",
        NotClosed { error: Phrase } => "無法保留草稿，分頁未關閉：{error}",
        NotLeft { error: Phrase } => "無法寫入草稿，未離開這一頁：{error}",
        ExitBlocked { problem: Phrase } =>
            "{problem}。再關閉一次會直接結束，未存的變更將遺失。",
    }

    pub(crate) enum Save {
        Failed { error: Phrase } => "儲存失敗：{error}",
        Done { path: String } => "已儲存：{path}",
        DoneExposed { count: usize, path: String } =>
            "已儲存，有 {count} 處防窺沒有生效：{path}",
        DraftLeft { error: Phrase } => "已儲存，但{error}",
        DraftLeftExposed { count: usize, error: Phrase } =>
            "已儲存，有 {count} 處防窺沒有生效，但{error}",
    }

    pub(crate) enum Outside {
        Reloaded { path: String } => "檔案已被外部修改，已重新載入：{path}",
        Unsaved { path: String } => "檔案已被外部修改，但有未存的變更：{path}",
        GoneWithoutDraft { error: Phrase } => "檔案已不存在，且無法保留草稿：{error}",
        GoneWithDraft { path: String } => "檔案已不存在，未存的變更已保留為草稿：{path}",
    }
}
