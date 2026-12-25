use super::{Phrase, messages};

messages! {
    pub(crate) enum Dialog {
        Title => "設定",
        Appearance => "外觀",
        Images => "網路圖片",
        Keys => "快捷鍵",
        About => "關於",
    }

    pub(crate) enum Appearance {
        Theme => "主題",
        ThemeNote => "介面與閱讀區的配色。",
        Light => "淺色",
        Dark => "深色",
        Zoom => "字級",
        ZoomNote { min: u16, max: u16 } =>
            "閱讀區的字級倍率（{min}%～{max}%），和 Ctrl＋＝／－ 是同一個值；介面不跟著縮放。",
        Smaller => "縮小（Ctrl+－）",
        Larger => "放大（Ctrl+＝）",
        ResetZoom => "回到 100%",
        Language => "語言",
        LanguageNote => "介面文字使用的語言；跟隨系統時依照 Windows 的顯示語言。",
        FollowSystem => "跟隨系統",
    }

    pub(crate) enum Images {
        Policy => "預設載入方式",
        PolicyNote => "載入網路圖片時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。",
        Ask => "點了才載入",
        Always => "一律載入",
        AskNote => "點了才載入時：在文件裡點一下圖片只載入那一張，按標籤列下方的「載入網路圖片」載入這份文件全部的網路圖片；這兩種允許只記到關閉程式為止。",
        Hosts => "信任的網域",
        HostsNote => "這些網域（含子網域）的圖片不必點就會載入。",
        NoHosts => "還沒有信任的網域。",
        RemoveHost => "移除",
        HostInput => "輸入網域或網址，例如 example.com",
        AddHost => "加入",
        Cache => "圖片快取",
        CacheNote { days: u64, limit: String } =>
            "下載過的圖片保留 {days} 天、上限 {limit}；快取裡有的圖片不必允許也會直接顯示（不連網）。",
        CacheUnavailable => "找不到設定資料夾，沒有圖片快取。",
        CacheMeasuring => "目前大小：計算中…",
        CacheSize { size: String } => "目前大小：{size}",
        CacheClearing => "清除中…",
        ClearCache => "清除快取",
    }

    pub(crate) enum About {
        Tagline => "像逛書庫一樣，瀏覽 Markdown。",
        Description => "在本機 Markdown 文件之間透過分頁和連結瀏覽，\n並直接在排版後的畫面上編輯。",
        Version { version: &'static str } => "版本 {version}",
        Repository => "原始碼：",
        Fonts => "字型：Noto Sans TC、Noto Serif TC（SIL OFL 1.1）、DejaVu Sans Mono",
    }

    pub(crate) enum Notice {
        CacheCleared => "已清除圖片快取",
        HostTrusted { host: String } =>
            "已信任 {host}，這個網域的網路圖片之後會直接載入（可在設定中移除）",
        FileSetAside { path: String } => "偏好設定檔已損毀，已改名為 {path} 保留，並改用預設值。",
        FileUnreadable { error: Phrase } => "偏好設定無法讀取，這次改用預設值、不會寫入：{error}",
        SaveFailed { error: Phrase } => "無法寫入偏好設定：{error}",
    }
}
