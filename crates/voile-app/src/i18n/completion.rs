use super::{Phrase, messages};

messages! {
    pub(crate) enum Listing {
        Loading => "讀取中…",
        NoFiles => "沒有符合的資料夾或 Markdown 檔",
        NoSections => "沒有符合的章節",
    }

    pub(crate) enum Fault {
        NoDocument => "目前沒有開啟的文件，「#」前面要先寫檔案路徑",
        NoBackground => "無法啟動背景工作",
        BackgroundFailed { error: Phrase } => "無法啟動背景工作：{error}",
        TimedOut { seconds: u64 } => "讀取超過 {seconds} 秒沒有回應，再按一次 Tab 重試",
        Interrupted => "讀取時發生錯誤",
        FolderMissing { path: String } => "找不到這個資料夾：{path}",
        FolderDenied { path: String } => "沒有權限讀取這個資料夾：{path}",
        FolderUnreadable { path: String, error: Phrase } => "讀不到這個資料夾：{path}（{error}）",
        DocumentMissing { path: String } => "找不到這份文件：{path}",
    }
}
