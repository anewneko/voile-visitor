use super::{Phrase, untranslated};

untranslated! {
    pub(crate) enum Bar {
        Blocked { count: usize } =>
            "這份文件有 {count} 張網路圖片沒有載入。載入時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。",
        Load => "載入網路圖片",
        LoadNote => "只載入這份文件的網路圖片；在關閉程式之前，這份文件重新載入或再次開啟時也會自動載入",
        Trust => "一律信任這個網域",
        TrustNote { host: String } =>
            "之後 {host} 的網路圖片不必點就會載入；可在設定的「網路圖片」移除",
    }

    pub(crate) enum Caption {
        Named { alt: String, reason: Phrase } => "{alt}（{reason}）",
        Nameless { reason: Phrase } => "圖片（{reason}）",
    }

    pub(crate) enum Waiting {
        Loading => "載入中…",
        Blocked => "網路圖片，點一下載入",
    }

    pub(crate) enum Failure {
        NoPlace => "沒有指定圖片位置",
        UnsupportedAddress => "不支援的網址",
        Interrupted => "載入中斷",
        Folder => "這是資料夾，不是圖片",
        LargeFile => "檔案太大（超過 50 MB）",
        NotFound => "找不到檔案",
        NoPermission => "沒有權限讀取",
        Unreadable { error: String } => "無法讀取：{error}",
        UnsupportedFormat => "格式不支援",
        TooLarge { width: u32, height: u32 } => "圖片太大（{width}×{height}）",
        Damaged { error: String } => "圖片已損毀：{error}",
        Empty => "圖片沒有內容",
        ComplexSvg => "SVG 太複雜",
        InvalidSvg { error: String } => "SVG 無法解析：{error}",
        SvgWithoutSize => "SVG 沒有尺寸",
        LargeSvg => "SVG 太大",
        Gone => "網路上找不到這張圖",
        Refused { code: u16 } => "伺服器回應 {code}",
        TimedOut => "下載逾時",
        NoServer => "找不到伺服器（可能沒有連上網路）",
        NoConnection => "無法連線",
        LargeDownload => "檔案太大（超過 20 MB）",
        DownloadFailed { error: String } => "下載失敗：{error}",
    }
}
