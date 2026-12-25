use super::{Phrase, messages};

messages! {
    pub(crate) enum Bar {
        Blocked { count: usize } => {
            zh: "這份文件有 {count} 張網路圖片沒有載入。載入時，圖片所在的伺服器會得知你的 IP 位址與開啟時間。",
            en: if one(count) "1 online image in this document wasn't loaded. When it loads, the \
                 server that hosts it can see your IP address and the time you opened it."
                else "{count} online images in this document weren't loaded. When they load, the \
                 servers that host them can see your IP address and the time you opened them.",
            ja: "このドキュメントのオンライン画像 {count} 件は読み込まれていません。読み込むと、画像のある\
                 サーバーに IP アドレスと開いた時刻が伝わります。",
        },
        Load => {
            zh: "載入網路圖片",
            en: "Load online images",
            ja: "オンライン画像を読み込む",
        },
        LoadNote => {
            zh: "只載入這份文件的網路圖片；在關閉程式之前，這份文件重新載入或再次開啟時也會自動載入",
            en: "Loads the online images in this document only. Until you quit the app, they also \
                 load automatically when this document is reloaded or reopened.",
            ja: "このドキュメントのオンライン画像だけを読み込みます。アプリを終了するまでは、この\
                 ドキュメントを再読み込みしたり開き直したりしたときも自動で読み込みます。",
        },
        Trust => {
            zh: "一律信任這個網域",
            en: "Always trust this domain",
            ja: "このドメインを常に信頼",
        },
        TrustNote { host: String } => {
            zh: "之後 {host} 的網路圖片不必點就會載入；可在設定的「網路圖片」移除",
            en: "From now on, online images from {host} will load without a click. You can remove \
                 the domain under \"Online images\" in Settings.",
            ja: "これ以降、{host} のオンライン画像はクリックしなくても読み込まれます。設定の\
                 「オンライン画像」で削除できます。",
        },
    }

    pub(crate) enum Caption {
        Named { alt: String, reason: Phrase } => {
            zh: "{alt}（{reason}）",
            en: "{alt} ({reason})",
            ja: "{alt}（{reason}）",
        },
        Nameless { reason: Phrase } => {
            zh: "圖片（{reason}）",
            en: "Image ({reason})",
            ja: "画像（{reason}）",
        },
    }

    pub(crate) enum Waiting {
        Loading => { zh: "載入中…", en: "loading…", ja: "読み込み中…" },
        Blocked => {
            zh: "網路圖片，點一下載入",
            en: "online image, click to load",
            ja: "オンライン画像、クリックで読み込む",
        },
    }

    pub(crate) enum Failure {
        NoPlace => {
            zh: "沒有指定圖片位置",
            en: "no image location specified",
            ja: "画像の場所が指定されていません",
        },
        UnsupportedAddress => {
            zh: "不支援的網址",
            en: "unsupported address",
            ja: "対応していないアドレス",
        },
        Interrupted => {
            zh: "載入中斷",
            en: "loading was interrupted",
            ja: "読み込みが中断されました",
        },
        Folder => {
            zh: "這是資料夾，不是圖片",
            en: "this is a folder, not an image",
            ja: "画像ではなくフォルダーです",
        },
        LargeFile => {
            zh: "檔案太大（超過 50 MB）",
            en: "the file is larger than 50 MB",
            ja: "ファイルが 50 MB を超えています",
        },
        NotFound => {
            zh: "找不到檔案",
            en: "file not found",
            ja: "ファイルが見つかりません",
        },
        NoPermission => {
            zh: "沒有權限讀取",
            en: "no permission to read the file",
            ja: "読み取る権限がありません",
        },
        Unreadable { error: String } => {
            zh: "無法讀取：{error}",
            en: "couldn't be read: {error}",
            ja: "読み取れませんでした：{error}",
        },
        UnsupportedFormat => {
            zh: "格式不支援",
            en: "unsupported format",
            ja: "対応していない形式です",
        },
        TooLarge { width: u32, height: u32 } => {
            zh: "圖片太大（{width}×{height}）",
            en: "the image is too large: {width}×{height}",
            ja: "画像が大きすぎます：{width}×{height}",
        },
        Damaged { error: String } => {
            zh: "圖片已損毀：{error}",
            en: "the image is corrupted: {error}",
            ja: "画像が破損しています：{error}",
        },
        Empty => {
            zh: "圖片沒有內容",
            en: "the image is empty",
            ja: "画像の中身が空です",
        },
        ComplexSvg => {
            zh: "SVG 太複雜",
            en: "the SVG is too complex",
            ja: "SVG が複雑すぎます",
        },
        InvalidSvg { error: String } => {
            zh: "SVG 無法解析：{error}",
            en: "the SVG couldn't be parsed: {error}",
            ja: "SVG を解析できませんでした：{error}",
        },
        SvgWithoutSize => {
            zh: "SVG 沒有尺寸",
            en: "the SVG has no size",
            ja: "SVG にサイズがありません",
        },
        LargeSvg => {
            zh: "SVG 太大",
            en: "the SVG is too large",
            ja: "SVG が大きすぎます",
        },
        Gone => {
            zh: "網路上找不到這張圖",
            en: "the image wasn't found online",
            ja: "この画像はネット上に見つかりませんでした",
        },
        Refused { code: u16 } => {
            zh: "伺服器回應 {code}",
            en: "the server responded with {code}",
            ja: "サーバーの応答：{code}",
        },
        TimedOut => {
            zh: "下載逾時",
            en: "the download timed out",
            ja: "ダウンロードがタイムアウトしました",
        },
        NoServer => {
            zh: "找不到伺服器（可能沒有連上網路）",
            en: "server not found, you may be offline",
            ja: "サーバーが見つかりません。オフラインの可能性があります",
        },
        NoConnection => {
            zh: "無法連線",
            en: "couldn't connect",
            ja: "接続できませんでした",
        },
        LargeDownload => {
            zh: "檔案太大（超過 20 MB）",
            en: "the file is larger than 20 MB",
            ja: "ファイルが 20 MB を超えています",
        },
        DownloadFailed { error: String } => {
            zh: "下載失敗：{error}",
            en: "the download failed: {error}",
            ja: "ダウンロードできませんでした：{error}",
        },
    }
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::{Bar, Caption, Failure, Waiting};
    use crate::i18n::apply;

    fn captions() -> [String; 3] {
        let alt = "Map".to_owned();
        let reason = Failure::TooLarge {
            width: 9000,
            height: 8000,
        };
        [
            Caption::Named {
                alt,
                reason: reason.into(),
            },
            Caption::Nameless {
                reason: Failure::LargeFile.into(),
            },
            Caption::Nameless {
                reason: Waiting::Blocked.into(),
            },
        ]
        .map(|caption| caption.to_string())
    }

    #[test]
    fn captions_read_as_one_phrase() {
        assert_eq!(captions()[0], "Map（圖片太大（9000×8000））");
        apply(LanguageChoice::Fixed(Language::English));
        assert_eq!(
            captions(),
            [
                "Map (the image is too large: 9000×8000)",
                "Image (the file is larger than 50 MB)",
                "Image (online image, click to load)",
            ]
        );
        apply(LanguageChoice::Fixed(Language::Japanese));
        assert_eq!(
            captions(),
            [
                "Map（画像が大きすぎます：9000×8000）",
                "画像（ファイルが 50 MB を超えています）",
                "画像（オンライン画像、クリックで読み込む）",
            ]
        );
    }

    #[test]
    fn the_bar_follows_the_number_of_images() {
        apply(LanguageChoice::Fixed(Language::English));
        let bar = |count| Bar::Blocked { count }.to_string();
        assert!(bar(1).starts_with("1 online image in this document wasn't loaded. When it"));
        assert!(bar(2).starts_with("2 online images in this document weren't loaded. When they"));
    }
}
