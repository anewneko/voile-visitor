use super::{Phrase, messages};

messages! {
    pub(crate) enum Common {
        Cancel => "取消",
        Place => "位置",
        Archived => "已歸檔",
        IncludeArchived => "包含已歸檔",
        NoBackground => "無法啟動背景工作",
        IndexLater { error: Phrase } => "書庫索引稍後才會更新（{error}）",
        IndexLaterNote { error: Phrase } => "書庫索引稍後才會更新：{error}",
        Because { name: String, reason: Phrase } => "{name}：{reason}",
        Bullet { line: Phrase } => "・{line}",
    }

    pub(crate) enum Notice {
        OpenedInBackground { path: String } => "已在背景分頁開啟：{path}",
        DocumentGone { path: String } => "找不到這份文件，可能已被移動、改名或刪除：{path}",
    }

    pub(crate) enum Blocked {
        PromptBeforeDelete => "請先處理分頁上的詢問卡片，再刪除",
        PromptBeforeRename => "請先處理分頁上的詢問卡片，再重新命名",
        UnsavedBeforeDelete { name: String } => "「{name}」有未存的變更，請先儲存或捨棄後再刪除",
        UnsavedBeforeRename { name: String } => "「{name}」有未存的變更，請先儲存或捨棄後再重新命名",
        UnsavedBeforeMove { name: String } => "「{name}」有未存的變更，請先儲存或捨棄後再改名／移動",
        DraftBeforeDelete { path: String } => "{path} 有未存的草稿，請先開啟並儲存或捨棄後再刪除",
        DraftBeforeRename { path: String } => "{path} 有未存的草稿，請先開啟並儲存或捨棄後再重新命名",
        DraftBeforeMove { path: String } => "{path} 有未存的草稿，請先開啟並儲存或捨棄後再改名／移動",
    }
}
