use super::{List, Phrase, untranslated};

untranslated! {
    pub(crate) enum Backlinks {
        Title => "反向連結",
        TitleCounted { count: usize } => "反向連結（{count}）",
        Checking => "查詢中…",
        Nothing => "沒有其他文件連到這裡。",
        Failed { error: Phrase } => "無法查詢反向連結：{error}",
        Row { place: String, count: usize } => "{place}　{count} 個連結",
    }

    pub(crate) enum Broken {
        Count { count: usize } => "斷鏈（{count}）",
        CountUnknown => "斷鏈（？）",
        CountPending => "斷鏈（…）",
        Updating => "更新中…",
        Nothing => "沒有斷掉的連結。",
        Failed { error: Phrase } => "無法檢查斷鏈：{error}",
        FileMissing => "找不到檔案",
        HeadingMissing => "找不到標題",
        Repair => "修復…",
    }

    pub(crate) enum Moving {
        Picker => "改名／移動到…（只能在同一個書庫內）",
        NoDocument => "沒有開啟的文件可以改名或移動",
        NotLoaded => "這一頁沒有載入文件，無法改名或移動",
        PromptOpen => "請先處理分頁上的詢問卡片，再改名或移動",
        NotInLibrary => "只有書庫內的文件可以改名或移動（在「⋯」選單的「書庫」新增書庫）",
        Failed { error: Phrase } => "無法改名／移動：{error}",
        Followed { path: String } => "文件已被移到 {path}，分頁已跟到新位置",
        DocumentMoved { name: String, documents: usize, links: usize } =>
            "已移到 {name}，更新了 {documents} 份文件中的 {links} 個連結",
        FolderRenamed { name: String, documents: usize, links: usize } =>
            "資料夾已改名為 {name}，更新了 {documents} 份文件中的 {links} 個連結",
        Skipped { count: usize, names: List<String> } =>
            "{count} 份文件在移動途中被其他程式修改，沒有更新：{names}",
    }
}
