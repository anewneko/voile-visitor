use super::{Phrase, messages};

messages! {
    pub(crate) enum Bar {
        NewTab => "新分頁",
        NewTabTip => "新分頁（Ctrl+T）",
        CloseTab => "關閉分頁",
        CloseDialog => "關閉（Esc）",
        Address => "輸入檔案路徑或搜尋書庫，按 Enter",
        Back => "上一頁（Alt+←）",
        Forward => "下一頁（Alt+→）",
        ZoomTip => "閱讀區的字級（Ctrl+＝ 放大、Ctrl+－ 縮小）；按一下回到 100%",
    }

    pub(crate) enum Welcome {
        Help => "按「開啟檔案…」（Ctrl+O）、把 .md 檔拖進視窗，或在上方網址列輸入路徑。",
        Open => "開啟檔案…",
        Create => "新增檔案…",
        CreateTip => "選位置與檔名，建立空白的 Markdown 檔案並開始編輯（Ctrl+N）",
        About { app: &'static str } => "關於 {app}（F1）",
        Drafts => "未存的草稿",
        DraftsNote => "這些檔案有上次未存的變更，點一下開啟並還原。",
    }

    pub(crate) enum Problem {
        Missing => "找不到這份文件",
        MissingDetail => "檔案不存在，可能已被移動、改名或刪除。",
        MissingWithDraft =>
            "檔案不存在，可能已被移動、改名或刪除。\n\n\
             這份文件有未存的草稿（上次未存的變更），沒有遺失。\
             檔案回到原路徑時會自動載入並還原草稿；\
             若檔案已刪除，可在原路徑建立同名的空白檔案，再選「使用我的草稿」。",
        CannotOpen => "無法開啟這份文件",
        Folder => "這是資料夾，不是 Markdown 檔案",
        NotMarkdown =>
            "連結指向的不是 Markdown 檔案（副檔名須為 .md、.markdown 等）。\
             要以 Markdown 顯示，請用「開啟檔案」或拖進視窗。",
        NotText =>
            "內容不是 UTF-8 文字，可能是圖片、執行檔等二進位檔案，或使用其他編碼（例如 Big5）。",
        GoBack => "回上一頁",
        Reload => "重新載入",
    }

    pub(crate) enum FilePicker {
        Title => "開啟檔案（一律以 Markdown 顯示）",
        Text => "文字檔",
        All => "所有檔案",
    }

    pub(crate) enum Notice {
        FontFallback => "內建字型無法載入，改用微軟正黑體與 Consolas",
        SessionUnreadable { error: Phrase } =>
            "上次的瀏覽狀態無法讀取，以空白狀態開啟。{error}",
        UnsupportedLink { url: String } => "不支援這種連結，未開啟：{url}",
        OpenedInNewTab { path: String } => "已在新分頁開啟：{path}",
        NoHeading { anchor: String } => "這份文件裡找不到標題「#{anchor}」",
        OpeningExternal { url: String } => "以系統預設程式開啟：{url}",
        ExternalFailed { url: String, error: Phrase } => "無法開啟外部連結 {url}：{error}",
    }

    pub(crate) enum Handover {
        Failed { error: Phrase } => "無法把檔案交給已開啟的視窗。{error}",
        NoAnswer { app: &'static str } =>
            "{app}已經開著，但沒有回應，所以沒有開啟檔案。請稍後再試，或先關閉已開啟的視窗。",
    }
}
